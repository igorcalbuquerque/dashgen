# DashGen

**English** · [Português](README.pt-BR.md)

A Rust AI agent that turns a **raw CSV** into an **interactive, self-contained HTML
dashboard** (Chart.js via CDN). The agent **decides on its own** which charts make sense from
the *actual column types* — nothing hardcoded.

> _Built just for fun — a hands-on experiment, not a product._

The (ReAct) agent loop is implemented **by hand**, with no framework and **no LLM SDK**: we
talk raw HTTP to each API. It is **multi-provider** — the same loop runs over **Anthropic,
OpenAI or Gemini**, chosen at runtime. Two interfaces sit on top of one core: a **CLI**
(`dashgen`) and a **desktop GUI** (`dashgen-gui`, Tauri) for Windows, Linux and macOS. The
project is a **Cargo workspace** with three crates: `core` (the agent), `cli` and `gui`.

![DashGen desktop GUI](assets/screenshot.png)

## Install dependencies (once)

One script installs **everything** — the Rust toolchain + the system libraries the GUI needs
(WebKitGTK) — detecting your OS/distro, so you don't hunt for packages one by one:

```bash
# Linux / macOS
bash scripts/setup.sh                 # Rust + system libs
bash scripts/setup.sh --with-ant      # also install the Anthropic CLI (for browser login)
```

```powershell
# Windows (PowerShell)
./scripts/setup.ps1                   # Rust + Build Tools + WebView2
```

Covers Arch/Manjaro, Debian/Ubuntu, Fedora/RHEL, openSUSE and macOS; it is idempotent. The
**CLI** only needs Rust; the **GUI** also needs the system libs.

> Why a script and not `cargo`? Cargo deps are resolved at build time. What's missing are
> **system** libraries (e.g. `webkit2gtk-4.1`) that Cargo does not install and whose names
> differ per distro. Manual lists are in [GUI → Prerequisites](#prerequisites).

## Quick start (CLI)

### 1. Get a credential

Pick **one** provider and grab its API key (or, on Anthropic, use browser login):

| Provider  | Where to get the key                            | Variable            |
|-----------|-------------------------------------------------|---------------------|
| Anthropic | https://console.anthropic.com  (`sk-ant-…`)     | `ANTHROPIC_API_KEY` |
| OpenAI    | https://platform.openai.com    (`sk-…`)         | `OPENAI_API_KEY`    |
| Gemini    | https://aistudio.google.com (Google AI Studio)  | `GEMINI_API_KEY`    |

Anthropic-only alternative — **browser login** (no key needed), via the official `ant` CLI:

```bash
ant auth login     # opens the browser, does the OAuth, stores the token (once)
```

### 2. Configure the credential

Either **A** or **B** (one key is enough — the provider is auto-detected):

```bash
# A) .env file (recommended)
cp .env.example .env
# edit .env and fill in the key of your chosen provider

# B) environment variable
export ANTHROPIC_API_KEY=sk-ant-...    # or OPENAI_API_KEY / GEMINI_API_KEY
```

### 3. Run

```bash
cargo run -p dashgen-cli              # uses vendas.csv
```

The first run compiles and downloads dependencies. You'll see a startup line and the agent
working, e.g.:

```
DashGen · provider=anthropic · model=claude-sonnet-4-6 · auth=api-key · csv=vendas.csv
· ferramenta: analisar_csv
· ferramenta: salvar_dashboard

Dashboard generated with N charts from vendas.csv.

Open 'dashboard.html' in your browser.
```

### 4. See the result

The CLI writes **`dashboard.html`** to the current directory. Open it:

```bash
xdg-open dashboard.html     # Linux
open dashboard.html         # macOS
```

Charts reflect the **column types** of `vendas.csv`: bars per category, a line for the time
series (`data` × `receita`), a numeric histogram and/or a scatter of two numeric columns.
(If it opens with no charts, the browser likely had no internet to fetch the Chart.js CDN.)

### Useful variations

```bash
cargo run -p dashgen-cli -- path/to/other.csv        # another CSV (default: vendas.csv)
DASHGEN_PROVEDOR=openai cargo run -p dashgen-cli      # force a provider (if you have >1 key)
DASHGEN_MODELO=gpt-4o-mini cargo run -p dashgen-cli   # override the default model
cargo run -p dashgen-cli -- --help                   # all options
```

Default model per provider (override with `DASHGEN_MODELO`):

| Provider  | API key             | Default model        |
|-----------|---------------------|----------------------|
| Anthropic | `ANTHROPIC_API_KEY` | `claude-sonnet-4-6`  |
| OpenAI    | `OPENAI_API_KEY`    | `gpt-4o`             |
| Gemini    | `GEMINI_API_KEY`    | `gemini-2.5-flash`   |

### Offline test (no key, no network)

```bash
cargo test -p dashgen-core     # CSV type inference, date/number parsing, HTML validation
```

### Troubleshooting

| Message / symptom                                | What to do                                                |
|--------------------------------------------------|-----------------------------------------------------------|
| `nenhuma credencial encontrada`                  | Do step 2 (set a key) or `ant auth login`.                |
| `encontrei chaves de mais de um provedor (...)`  | Set `DASHGEN_PROVEDOR=anthropic\|openai\|gemini`.         |
| API error (401 / ...)                            | Invalid key / no credit, or wrong provider.               |
| dashboard opens but has no charts                | No internet — the Chart.js CDN didn't load.               |
| `não consegui executar ant`                      | Browser login needs the Anthropic CLI `ant` installed.    |

## GUI

`dashgen-gui` is a **Tauri** app (native window, system webview). You pick the
provider/credential, choose the CSV via a native dialog, click **Generate**, watch a
**progress bar**, and on completion the dashboard is **saved to your Downloads folder** with
an **Open in browser** button.

Credentials in the GUI: paste an API key (optionally **save it securely in the OS keychain**
so you don't retype it), leave it blank to use the environment/`.env`, or — Anthropic only —
toggle **browser login** (runs `ant auth login`, no key).

### Prerequisites

Recommended: run [`scripts/setup.sh`](#install-dependencies-once). To install manually:

- **Linux**: WebKitGTK (Tauri v2). E.g.:
  - Debian/Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev libsoup-3.0-dev librsvg2-dev`
  - Fedora: `sudo dnf install webkit2gtk4.1-devel gtk3-devel libsoup3-devel librsvg2-devel`
  - Arch: `sudo pacman -S webkit2gtk-4.1 gtk3 libsoup3 librsvg`
- **Windows**: WebView2 (ships with Windows 11; on 10, install the "Evergreen Runtime").
- **macOS**: just the Xcode Command Line Tools (`xcode-select --install`).

> Secure key storage (Linux) needs a running Secret Service daemon (e.g. `gnome-keyring`,
> which `setup.sh` installs).

### Run

```bash
cargo run -p dashgen-gui
```

Dev mode needs neither Node nor the Tauri CLI — the frontend is static and embedded in the
binary. To build native installers, `cargo install tauri-cli` and run `cargo tauri build`
from `gui/`.

## Architecture

A Cargo workspace with three crates — two thin interfaces over one shared core:

```
dashgen/ (workspace)
├── core/  ── LIBRARY: the agent
│     ├── agente.rs      ── ReAct loop, fully NEUTRAL (knows only tipos.rs)
│     ├── tipos.rs       ── neutral conversation types + ProvedorLLM trait
│     ├── ferramentas.rs ── analisar_csv + salvar_dashboard (std-only CSV parsing)
│     └── provedores/    ── neutral history ⇄ each API's wire format
│           ├── anthropic.rs (/v1/messages)
│           ├── openai.rs    (/v1/chat/completions)
│           └── gemini.rs    (:generateContent)
├── cli/   ── binary `dashgen`     (terminal; progress on stderr)
└── gui/   ── binary `dashgen-gui` (Tauri; progress via events; saves to Downloads)
```

The key design point: **the loop never knows which provider — or which interface — it's
talking to.** It works on neutral types (`Mensagem`, `ChamadaFerramenta`, `ResultadoChamada`,
`Passo`) and reports progress through a callback. Each provider implements the `ProvedorLLM`
trait, translating the neutral history to/from its wire format. **Adding a 4th provider** =
implement the trait + one arm in the `Provedor` enum; **changing interface** = a new thin
layer over `core`. The loop and the tools don't change.

## The agent loop, step by step (interview material)

Each turn, the provider: builds the request in its own format from the neutral history, sends
it, **re-appends the assistant turn** to the history, and returns a `Passo` (`Final` or
`Chamadas`). The loop runs the requested tools and feeds the results back.

- **Why re-append the assistant turn?** The API is *stateless* — every call sends the whole
  history. The tool requests must be in the history so the next round's results have a
  referent; otherwise the model "forgets" it asked for a tool and the correlation id is
  orphaned.
- **Why does the result reference the call id?** A turn may request N tools; the id matches
  each result to its call. (Anthropic/OpenAI return their own id; Gemini matches by name —
  so in the neutral model we use the name as the id.)
- **Why does the loop end when the provider stops asking for a tool?** "Asked for a tool"
  means "one more step"; any other stop (`end_turn`/`stop`/...) means the final answer. A
  max-iterations cap prevents infinite loops.

## The two tools

1. **`analisar_csv(path)`** — std-only CSV parsing (split by line/comma), tolerant of
   **locale/financial formatting** (`R$`, thousands `.`/space, decimal comma; ISO and
   `dd/mm/yyyy` dates). Returns metadata **plus ready-to-plot real aggregates**: per-column
   type + nulls; for numerics min/max/mean and a `histograma` (bins); for categoricals
   `top_categorias` with counts; for dates the range; and `series_temporais` (each numeric
   summed per date). This is what lets the model **decide** the charts from real data.
2. **`salvar_dashboard(html)`** — validates minimal well-formedness (`<html>/<head>/<body>`
   opened/closed + a Chart.js CDN `<script>`) and writes the file (current dir for the CLI;
   Downloads for the GUI). If invalid, it does **not** write and returns a descriptive error
   for the agent to fix and retry.

The system prompt requires the model to use **only** the numbers returned by `analisar_csv`
(never invent data), **one chart per relationship** (no duplicates), and to add an
**Insights** section. Dashboard quality regressions are usually fixed here — richer
aggregates and/or a stronger prompt — not in rendering.

## Per-provider type modeling

The three tool-use wire formats differ a lot; each provider module encapsulates that:

- **Anthropic** — polymorphic content blocks via a serde tagged enum
  `#[serde(tag = "type", rename_all = "snake_case")]`: `text` / `tool_use` / `tool_result`.
- **OpenAI** — `message.tool_calls` with `arguments` as a **JSON string** (parsed on the way
  back); each result is a separate `role: "tool"` message with `tool_call_id`.
- **Gemini** — `contents` with `user`/`model` roles; "parts" are objects with optional fields
  (`functionCall` / `functionResponse`). No tool-call id (matched by name).

## Errors

No `anyhow`/`thiserror`: a hand-written `Erro` enum implements `Display` and
`std::error::Error` (see `core/src/erro.rs`), honoring the minimal-dependency rule for the
core and making every failure mode explicit at the type level.

## Dependencies

- **`core`** (the agent): minimal — `reqwest`, `serde` + `serde_json`, `tokio`. No LLM SDK,
  no agent framework — talk to APIs over raw HTTP.
- **`cli`**: `dashgen-core` + `dotenvy`.
- **`gui`**: `dashgen-core` + `tauri`, `tauri-plugin-dialog`, `keyring`. The minimal-dependency
  rule applies **to the core**; the weight of a cross-platform GUI stays isolated in this crate.

## License

MIT — see [LICENSE](LICENSE).
