# Identity

**One local-first, cross-platform Rust and Tauri 2 application uniting sixteen personal tools, a strict privacy membrane, an embedded 3D sacred geometry studio, and self-propagating offline artifacts.**

Identity runs as a single native desktop binary on Windows, macOS, and Linux, with zero accounts, zero telemetry, zero cloud lock-in, and zero external runtime dependencies.

> **Open Source (MIT):** Everything in this repository is free to inspect, run, fork, and adapt. Local data stays in plain, append-only files on your own disk.

---

## Why Identity Exists: The Force of the Concrete, the Form of the Subtle

Most personal software fails in one of two ways. Either it stays private and philosophical without touching the real world, or it spreads through urgency, dark patterns, tracking, and platform lock-in.

Identity takes a third path:

1. **The force of the concrete:** Identity solves tangible everyday friction (extra-work approvals, variant quotes, reading ebooks, logging MMA training, picking a date with friends, organizing notes, composing geometry and sound) and exports finished, zero-account HTML artifacts that travel over WhatsApp, email, or files and work on any phone in seconds.
2. **The form of the subtle:** Every outgoing artifact passes through a real Rust gate called **`handproof`** that enforces five measurable laws before a single byte leaves the machine:
   - **`underquiet`**: stillness is the baseline; nothing blinks, counts, or demands attention without a real event from the world.
   - **`plainlit`**: costs, delays, and uncertainties stand in the same light and type size as benefits.
   - **`heldloose`**: trials happen on reversible branches (`PROEF`); leaving never takes more clicks than entering.
   - **`warmno`**: declining or postponing gets the exact same visual weight and dignity as saying yes.
   - **`truesit` / `widekeen`**: one clear focal point per screen in a generous field.
3. **Nameless propagation (`Gebruik dit format`):** Any receiver can open an exported card offline without an account, compare options without triggering a read receipt, and tap **Gebruik dit format** to generate their own clean card for someone else. Zero customer data from the original sender leaks into the copy, and zero phone-home telemetry exists anywhere in the code.

---

## Screenshots

### 1. The Calm Start Screen (Fresnel Point)
Seven quiet elements on an obsidian and warm-gold canvas: the live Fresnel plate in the center, one input line below (*Snede*, `?` search, `/` commands), four edge directions, and a 136.10 Hz tuning fork.

![Identity Start Screen](docs/screenshots/01-punt.png)

### 2. Kosmos: All 16 Domains and the Privacy Wall (`Muur`)
Press `-` or click the bottom edge to zoom out to all 16 domains arranged cleanly around the ring (including **Flow State**, **Leeslamp**, **Fightloop**, **Yantra**, **Taal**, **Wanneertje**, and **Meetbank**), with client-isolated `Muur` domains separated across the vertical wall and the King Wen `Dagstaat` below.

![Identity Kosmos View](docs/screenshots/02-kosmos.png)

### 3. Embedded Yantra Nalicht 3D Studio (`/nalicht`)
The full offline **Yantra Nalicht 3D Studio** runs natively inside Identity with 52 interactive WebGL worlds: 7 rotatable 3D Indian temples, 3 infinite-dimensional spaces, 14 Vedantic deity yantras, 6 4D+ flowers, 8 Lichtsmidse fusions, Etz Chaim Sefirot, I Tjing Q6, Sri Yantra, and Tibetan Thangkas.

![Identity Yantra Nalicht 3D Studio](docs/screenshots/03-yantra-nalicht.png)

### 4. Concrete Spore-Artifact Builder (`/spore`)
Build a `handproof`-verified offline card (Meerwerkkaart, Variant-offerte, Overdrachtskaartje, Besliskaart, or Wanneertje), inspect it inside an isolated sandboxed preview, and share a single self-contained HTML file that works on any phone without an account.

![Identity Concrete Spore Card](docs/screenshots/04-spore-meerwerkkaart.png)

### 5. Leeslamp: Local Ebook Library and 6-Material Reader (`/leeslamp`)
Quiet local-first ebook management with all six authentic Leeslamp reading materials (Dag, Sepia, Grijs, Schemer, Nacht, Zwart), copper progress tracking, local auto-categorization, format-aware deduplication (EPUB wins over PDF while preserving furthest progress), and offline HTML reading export.

![Identity Leeslamp Reader](docs/screenshots/05-leeslamp-lezer.png)

### 6. Fightloop: MMA Training Intelligence and Round Timer (`/fightloop`)
Pure-Rust MMA training tracker featuring Foster sRPE load logging, descriptive ACWR spike detection, a 56-day rolling progression ramp, all 18 science-backed conditioning protocols, 6 fighter systems (Khabib, McGregor, GSP, Demetrious Johnson, Adesanya, Pereira), 2/5/12-day spaced-repetition skills journal, ISSN 2025 weight-descent safety checks, and offline training cards.

![Identity Fightloop Console](docs/screenshots/06-fightloop.png)

---

## All 16 Built-In Domains

| Domain | Command | What It Does |
| :--- | :--- | :--- |
| **Flow State** | `/flow` | Conversation folding with two transparent local watchers (open questions and unsourced claims) mapped onto Etz Chaim, aligned with the Rust `identity-wire` contract. |
| **Yantra + Yantra Nalicht** | `/yantra`, `/nalicht` | Deterministic Rust sacred geometry SVG plus the full embedded 3D WebGL Yantra Nalicht Studio (52 worlds). |
| **Leeslamp** | `/leeslamp` | Local ebook library, 6 reading materials, reading progress, auto-categories, dedupe, 4000/1500 lookup context, offline reader export. |
| **Fightloop** | `/fightloop` | MMA sRPE tracker, ACWR spike detector, 18 conditioning protocols, 6 Greats, 2/5/12d skills journal, ISSN 2025 weight safety, interval timer. |
| **Offerte** | `/offerte` | Exact integer-cent quotes, open-item tracking, transparent client HTML inside client-isolated `Muur` partitions. |
| **Wanneertje** | `/wanneertje` | 5-second availability planner with zero accounts and equal-weight reply generation. |
| **Taal** | `/taal` | Living Language lexicon seeded with 48 crisp distinctions across distortion, lift, and virtue, plus a 3-moment incubator for unnamed patterns. |
| **Nada** | `/nada` | 136.10 Hz tanpura, just-intonation shruti math, and deterministic WAV synthesis. *(An upgraded Nada Shesha Studio integration is planned next.)* |
| **Substrate** | `/substrate` | Exact unit measurements, conflict detection, and personal knowledge graph. |
| **Mnemos** | `/mnemos` | Memory and reflection store indexed with partition-scoped Dutch-stemmed BM25. |
| **Leesfeed** | `/leesfeed` | Algorithm-free RSS and Atom source feed with deduplication. |
| **Agent S** | `/agents` | Outgoing communication ledger with monotonic 3-per-week Amsterdam ISO-week budget and mandate enforcement. |
| **Picturing Museums (Kunst)** | `/kunst` | Bilingual art curation, rights validation, and exhibition sheets. |
| **Ritme** | `/ritme` | 64 King Wen I Tjing hexagrams, coin throws, and daily rhythm. |
| **Modern People** | `/modernpeople` | Open table and shared step coordination with strict private-fact exclusion. |
| **Meetbank** | `/meetbank` | Integer-microsecond median/p95 statistics and a one-way efficiency ratchet. |

Plus `/spore` for building standalone, `handproof`-verified offline Concrete Spore-Artifacts directly from any screen.

---

## Architecture

Identity is organized as a `#![forbid(unsafe_code)]` Rust 2024 workspace of six crates:

- `crates/openos-kern`: Domain-agnostic `Soort` trait and `Register`, Fresnel math, Amsterdam DST/ISO-week calendar, **`handproof`** gate (`Breuk`, `InterneBeoordeling`), and 4-part **`spore`** engine (`view`, `model`, `reflex`, SHA-256 `seal`).
- `crates/openos-membraan`: Sealed partition types (`Open`, `Eigen`, `Kluis`, `Muur`), `PubliekZicht<D>` and `KlantVrijgave<D>` compile-time non-interference guards, append-only JSONL + CRC32/SHA-256 commit log with torn-tail recovery, HMAC-SHA256 encrypted `Kluis`, per-partition BM25 search, universal `PROEF` undo/redo/A-B, and durable `STOP`.
- `crates/openos-domeinen`: All 16 real Rust domain engines (including **Flow State**, **Leeslamp**, **Fightloop**, **Taal**, and **Wanneertje**), registered dynamically without the kernel knowing any domain name.
- `crates/openos-server`: Hardened `127.0.0.1`-only Axum HTTP/WebSocket server with per-start constant-time session token, Host/Origin/CSP guards, isolated `/v1/voorvertoning/{id}` sandboxed preview route, and embedded Fresnel UI + Yantra Nalicht 3D Studio.
- `crates/openos-cli`: Standalone CLI and local server binary (`openos`).
- `crates/openos-desktop`: Cross-platform **Tauri 2** native desktop app (`openos-desktop`, window & product name **Identity**) that runs the full Rust kernel and server in-process on an ephemeral local port, with navigation locking and cross-platform downloads.

---

## Running and Building

### Prerequisites
- Rust toolchain (edition 2024, tested on Rust 1.99+)
- Platform WebView (Edge WebView2 on Windows, WKWebView on macOS, WebKitGTK on Linux)

### Build the Native Desktop App and CLI
```bash
cargo build --release -p openos-desktop -p openos-cli
```

- Start the native desktop window: `./target/release/openos-desktop` (or `openos-desktop.exe` on Windows)
- Or run the local web server via CLI: `./target/release/openos serve --port 4800`

### Run All Tests and Checks
```bash
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

All 138 tests (100 domain tests, 16 kernel tests including `handproof` and Generation-2 Spore reproduction, 18 membrane tests including 3 `compile_fail` non-interference doc-tests, and 4 end-to-end acceptance tests) pass with zero warnings.

---

## Keyboard Shortcuts and Commands

- Type plain text and press `Enter` to save a quick *Snede*.
- Type `?query` to search with Dutch-stemmed BM25 inside your active partition.
- Type `/flow`, `/leeslamp`, `/fightloop`, `/nalicht`, `/spore`, `/taal`, `/wanneertje`, `/offerte`, `/nada`, `/meetbank`, etc. to jump directly to any instrument.
- Press `-` to toggle **Kosmos** (all 16 domains); press `D` to switch between **Nacht** (obsidian and gold) and **Dag** (warm paper and copper).
- Hold the center Fresnel plate for 600 ms or press `Ctrl+.` to trigger durable **STOP** (`/verder` resumes).

---

## License

MIT License. See [LICENSE](LICENSE).
