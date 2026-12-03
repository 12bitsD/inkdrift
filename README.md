<div align="center">
  <img src="assets/brand/social-preview.png" alt="Inkdrift — Same prompt. A different frame. A visual canary for language models." width="1000">
  <h1>Inkdrift</h1>
  <p><strong>A visual canary for language models.</strong></p>
  <p>One prompt. Single frames or self-refining episodes. Judged only when you ask.</p>
  <p>
    <a href="https://github.com/12bitsD/inkdrift/actions/workflows/build.yml">Download a build</a> ·
    <a href="#quick-start">Quick start</a> ·
    <a href="#how-it-works">How it works</a> ·
    <a href="CONTRIBUTING.md">Contribute</a>
  </p>
  <p>
    <a href="https://github.com/12bitsD/inkdrift/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/12bitsD/inkdrift/build.yml?branch=main&style=flat-square&label=build&color=151515" alt="Build status"></a>
    <img src="https://img.shields.io/badge/macOS_%2B_Windows-local_app-151515?style=flat-square" alt="macOS and Windows local app">
    <img src="https://img.shields.io/badge/episodes_%2B_llm_judge-151515?style=flat-square" alt="Episodes and LLM judge">
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-151515?style=flat-square" alt="MIT license"></a>
  </p>
</div>

<br>

Inkdrift is a small desktop workbench for spotting visual drift in a model's SVG output. Keep a good result as the **Baseline**, run the same brief again, and inspect the **Current** frame side by side — with a local history of every attempt.

It is a canary, not a verdict. Inkdrift never scores anything automatically: an optional LLM judge scores a frame only when you explicitly ask, and every score records exactly which profile and model produced it.

<img src="assets/brand/workspace.png" alt="Inkdrift workspace showing Baseline and Current SVG frames beside local run history" width="1000">

## A small instrument, not a benchmark

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="assets/brand/icon-frames.svg" width="40" alt=""><br>
      <strong>Iterate, then compare.</strong>
      <p>Run a single frame or a long episode (up to 50 rounds) where each round critiques and rebuilds the previous SVG. Compare any two frames side by side with synchronized playback.</p>
    </td>
    <td width="33%" valign="top">
      <img src="assets/brand/icon-history.svg" width="40" alt=""><br>
      <strong>Keep the frames.</strong>
      <p>Model, prompt, timestamp, duration, token usage, and failures stay in a searchable local History. Load older frames only when you need them.</p>
    </td>
    <td width="33%" valign="top">
      <img src="assets/brand/icon-lock.svg" width="40" alt=""><br>
      <strong>Local by design.</strong>
      <p>API keys use macOS Keychain or Windows DPAPI. Generated SVG is sanitized and rendered under a restrictive CSP. No account is required.</p>
    </td>
  </tr>
</table>

## Quick start

### Download

Open [**Actions → latest successful build**](https://github.com/12bitsD/inkdrift/actions/workflows/build.yml) and download the artifact for your platform:

| Platform | Artifact | Package |
| --- | --- | --- |
| macOS Apple Silicon | `inkdrift-macos-arm64` | arm64 ZIP |
| macOS Intel | `inkdrift-macos-x64` | x64 ZIP |
| Windows x64 | `inkdrift-windows-x64` | NSIS installer |

Builds are ad-hoc signed (so macOS validates the bundle structure) but are not signed with an Apple Developer ID or notarized. Only download packages from this repository's own Releases or Actions runs. If you downloaded `v0.3.0` and macOS reports that `InkDrift` is damaged and cannot be opened, delete it and install `v0.3.1` or later — the `v0.3.0` macOS bundles were missing their bundle-level code signature, which removing quarantine attributes cannot fix.

On macOS 15 and later, Gatekeeper blocks unnotarized downloads on first launch. Try opening `InkDrift.app` once, then choose **System Settings → Privacy & Security → Open Anyway**. Alternatively, after moving `InkDrift.app` to `/Applications`, remove the download quarantine flag:

```bash
xattr -dr com.apple.quarantine /Applications/InkDrift.app
```

### Configure a model

Open **Settings → Model profiles** and add:

1. A display name and provider type: **OpenAI-compatible** or **Anthropic**.
2. A Base URL, such as `https://api.openai.com/v1` or `https://api.anthropic.com`.
3. The exact model ID and provider API key.
4. Timeout and maximum output tokens (up to 1,000,000; the provider's own limits still apply).
5. Optional **Temperature**, **Top P**, and **Top K** sampling values. Leave a field blank to use the provider default instead of sending it.
6. Optional **Reasoning / Thinking** controls:
   - **OpenAI-compatible:** **Reasoning effort** sends `reasoning_effort` on `/chat/completions` and `reasoning: { "effort": ... }` on `/responses` (including Auto fallback). Older `o1` / `o3-mini` models only accept `low`, `medium`, or `high`; `none` and `minimal` require newer models.
   - **Anthropic:** **Extended thinking** sends `thinking: { "type": "enabled", "budget_tokens": N }` or `{ "type": "disabled" }`. When enabled, the thinking budget must be at least 1,024 and strictly less than **Max output tokens** (thinking tokens count toward that limit).
   - **Extra request parameters (JSON):** an optional JSON object merged into the request body for provider-specific dialects, overriding same-named fields. Examples:
     - Qwen (DashScope compatible mode): `{"enable_thinking": false}` or `{"enable_thinking": true, "thinking_budget": 4096}`
     - DeepSeek / Kimi / GLM (compatible mode): `{"thinking": {"type": "disabled"}}`
     - OpenRouter: `{"reasoning": {"effort": "low", "exclude": true}}`
     - Claude adaptive thinking: `{"thinking": {"type": "adaptive"}, "output_config": {"effort": "high"}}`

Use **Fork profile** to duplicate an existing profile with a new ID, including its endpoint, sampling and reasoning values, timeout, token budget, and encrypted API key. The key is never returned to the UI. Forking focuses the Model ID field so a variant can be saved with only a model change.

OpenAI-compatible profiles default to the **Auto** API route: Inkdrift calls `/chat/completions` first and retries once with `/responses` when the provider reports that the model does not support `chat_completions` (as with newer GPT models). You can also pin a profile to **Chat Completions** or **Responses** explicitly. Responses requests map the output token budget to `max_output_tokens` and omit Top K.

OpenAI temperature ranges from 0–2; Anthropic temperature ranges from 0–1. Top K is native to Anthropic; for OpenAI-compatible services it is passed through only when set, and the service may not support it.

While thinking is active (Anthropic **Enabled**, or OpenAI effort other than `none`), reasoning models reject sampling overrides, so Inkdrift omits **Temperature**, **Top P**, and **Top K** from the request and disables those fields in Settings. Reserved routing and token-limit keys (`model`, `messages`, `input`, `system`, `stream`, `tools`, `max_tokens`, `max_output_tokens`, `instructions`) cannot be set through Extra request parameters.

HTTPS is required for remote providers. Loopback HTTP is available for local development. Prompts and responses go to the provider you configure; **local app** describes storage, not local inference.

### Run the canary

The default brief is intentionally simple:

```text
Generate an SVG of Charmander riding a bicycle. Return only the SVG code, without Markdown fences or explanation.
```

Switch between **One-shot** and **Episode** modes above the brief. In **One-shot** mode, generate once; when you get a useful reference frame, choose **Set as baseline**, then generate again later and compare. The header action button, `Cmd / Ctrl + Enter`, and the brief's reset button always follow the selected mode.

The left sidebar keeps one persistent entry per profile under **Models**. Select different profiles and start them **concurrently**; each profile has one active generation at a time, with independent cancellation and History writes. While a model is connecting, the Current panel shows a spinner and an elapsed-time / timeout-budget bar. The bar measures time, not model completion. The top action bar is sticky so Settings and Generate/Cancel stay available while scrolling.

Every **History** record has its own delete action with confirmation. Opening a historical record compares it with the Baseline for that record's model and prompt without overwriting the brief currently being edited. Generating never replaces a Baseline automatically.

<table>
  <tr>
    <td><code>Cmd / Ctrl + Enter</code></td>
    <td>Generate a frame (One-shot) or run an Episode</td>
    <td><code>↑ / ↓</code></td>
    <td>Move through History</td>
  </tr>
  <tr>
    <td><code>Cmd / Ctrl + B</code></td>
    <td>Set the current frame as Baseline</td>
    <td><code>Esc</code></td>
    <td>Close the active dialog or History drawer</td>
  </tr>
</table>

Baselines are scoped by **model profile + prompt hash**. Generating never replaces a Baseline, and an old frame cannot be assigned to a different prompt by accident.

### Episodes

Switch to **Episode** mode to see round controls and the episode timeline. **Run episode** starts a long self-refining loop (1–50 rounds, default 50). Every round is a real, independent model call: its prompt contains the previous round's SVG plus a structured critique-and-refine instruction, and its raw response, sanitized SVG, and metadata are persisted immediately — even if you cancel or the app restarts. A failed round stops the episode; cancelling keeps every completed round. Episodes interrupted by an app restart are marked **Interrupted** on the next launch.

### LLM judge

Pick any configured profile and choose **Score this frame**, or choose **Score all** to run every profile's judge concurrently; starting one judge never blocks another. The judge returns a single overall score (0.0–10.0) plus a brief critique under a strict deduction rubric (`judge-v2-strict`): most competent outputs land in 3.0–6.5, 8.0+ requires refined portfolio-grade craft, and 9.0+ is reserved for near-flawless work. A response that doesn't parse is recorded as **failed**, never as a default score. Every score freezes the judge's identity (profile name, model ID, prompt version, timestamp) and is flagged **self-judged** when the judge profile is the frame's own profile. Episodes never call the judge on their own — 50 rounds stay 50 paid calls.

### Animated SVG

Sanitized SVG may use SMIL animation (`animate`, `animateTransform`, `animateMotion`, `set`); scripts, event handlers, external resources, `foreignObject`, CSS keyframes, and animations that retarget `href`/`style`/event attributes are stripped. Animated frames play in the Compare Lab with play/pause/replay — pause freezes the current frame, replay restarts from zero, and **Sync playback** drives both frames with the same command.

### Compare Lab

Pick a model profile on each side to compare their saved **Baselines** for the current brief side by side, with synced SMIL playback and the latest score for each baseline. Scores always stay attached to the frame they were given to.

## How it works

```text
React renderer · sandboxed, no Node integration
  │ typed commands + events · no API key
Tauri 2 (Rust) · system WebView
  ├─ OS keychain + local files
  └─ one Python worker per generation (bundled PyInstaller sidecar)
       └─ nextloop==1.1.0rc1 · AgentLoop + OpenAIProvider / AnthropicProvider
            ├─ OpenAI-compatible /chat/completions (auto-fallback to /responses)
            └─ Anthropic /v1/messages
```

Each generation — single or episode round — is one Nextloop turn with one model call, no tools, no automatic retries, and no persistent agent session. Judging uses the same one-turn path with a separate task flag and a strict JSON schema. SVG output is bounded and sanitized to remove scripts, event handlers, external resources, navigation, XML doctypes/entities, and other active content; only the SMIL animation subset is allowed through.

History thumbnails read only the SVG payload, not the full raw response. The initial view renders 50 records and loads older records in batches, keeping startup work bounded as the archive grows.

### Local data

Inkdrift keeps using the former Electron `userData` directory, so existing
installs load their history and settings unchanged:

- macOS: `~/Library/Application Support/inkdrift/`
- Windows: `%APPDATA%/inkdrift/`
- Linux: `~/.config/inkdrift/`

API keys live in the OS keychain (macOS Keychain, Windows DPAPI, Secret
Service). When the keychain is unavailable, saving or reading a key fails —
there is no plaintext fallback. Profiles created by the Electron version
carry an `encryptedKey` blob that cannot be migrated; those profiles are
marked and simply need their key re-entered once. The legacy blob is left
untouched in `settings.json`.

`history/` contains metadata, raw responses, and sanitized SVGs.
`baselines.json` stores explicit Baseline selections. `episodes.json` tracks
long-running episodes and their round run IDs; `judges.json` stores every
judge score with its frozen judge identity. JSON writes use temporary files
and atomic renames; failed run writes clean up their partial files. Older
history files without episode or judge fields load unchanged.

## Development

Requirements: **Node.js 22+**, **pnpm 12.5.1**, **Python 3.11**, **stable Rust toolchain** (rustup default).

```bash
pnpm install
python3.11 -m venv .venv
.venv/bin/python -m pip install -e 'worker[dev,build]'
# Windows: .venv/Scripts/python -m pip install -e 'worker[dev,build]'
pnpm build:worker
pnpm dev   # vite renderer + cargo tauri dev
```

<details>
  <summary><strong>Checks and packaging</strong></summary>

  <br>

  ```bash
  pnpm lint
  pnpm typecheck
  pnpm test
  pnpm build:renderer
  .venv/bin/python -m mypy worker/src
  .venv/bin/python -m ruff check worker
  .venv/bin/python -m ruff format --check worker
  .venv/bin/python -m pytest worker/tests
  pnpm build:worker  # Tauri validates this resource during Rust checks too
  cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
  cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
  cargo test --manifest-path src-tauri/Cargo.toml
  ```

  Style gate (bits v0.7.1, same as CI):

  ```bash
  cargo install --git https://github.com/12bitsD/bits-style --tag v0.7.1 --locked bits-style
  bits style check --diff --commit HEAD --format compact
  ```

  Violations fail the gate; warnings are advisory and are not mechanically zeroed.

  Build the desktop package for the current OS (macOS `.app`, Windows NSIS, Linux `.deb`/`.AppImage`; the PyInstaller worker is bundled as a resource):

  ```bash
  pnpm build:worker   # once per platform
  pnpm build          # renderer + cargo tauri build
  ```

  PyInstaller does not provide a general cross-platform worker build, so macOS and Windows packages are built on their own runners. CI produces the macOS ZIP and Windows NSIS installer and fails the build when an artifact exceeds 30,000,000 bytes. CI uploads only the final ZIP / installer, not duplicate unpacked application directories.

</details>

## Boundaries

- No automatic scoring: the LLM judge runs only on explicit request, and episodes never trigger judge calls by themselves.
- No model ranking or trend analysis: scores are per-frame evidence with a named judge, not a leaderboard.
- No multi-step agent, tool use, persistent Nextloop event store, web server, or account system — episode rounds are independent one-turn calls.
- No claim that one SVG represents general model intelligence.
- Mock-provider checks validate the application and Nextloop execution path, never external model quality.

## License

Inkdrift is available under the [MIT License](LICENSE). Geist, Geist Mono, and Instrument Serif are distributed under the SIL Open Font License; their notices are included in `public/licenses/`.

## Community

- [Contributing guide](CONTRIBUTING.md)
- [Report a bug](https://github.com/12bitsD/inkdrift/issues/new?template=bug_report.yml)
- [Suggest an improvement](https://github.com/12bitsD/inkdrift/issues/new?template=feature_request.yml)
- [Security policy](SECURITY.md)
- [Code of conduct](CODE_OF_CONDUCT.md)

<br>

<div align="center">
  <img src="assets/brand/mark.svg" width="44" alt=""><br>
  <code>TWO FRAMES. ONE SIGNAL.</code>
</div>
