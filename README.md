<div align="center">
  <img src="assets/brand/social-preview.png" alt="Inkdrift — Same prompt. A different frame. A visual canary for language models." width="1000">
  <h1>Inkdrift</h1>
  <p><strong>A visual canary for language models.</strong></p>
  <p>One prompt. Two points in time. No score — just the frames.</p>
  <p>
    <a href="https://github.com/12bitsD/inkdrift/actions/workflows/build.yml">Download a build</a> ·
    <a href="#quick-start">Quick start</a> ·
    <a href="#how-it-works">How it works</a> ·
    <a href="CONTRIBUTING.md">Contribute</a>
  </p>
  <p>
    <a href="https://github.com/12bitsD/inkdrift/actions/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/12bitsD/inkdrift/build.yml?branch=main&style=flat-square&label=build&color=151515" alt="Build status"></a>
    <img src="https://img.shields.io/badge/macOS_%2B_Windows-local_app-151515?style=flat-square" alt="macOS and Windows local app">
    <img src="https://img.shields.io/badge/no_score-just_frames-151515?style=flat-square" alt="No score, just frames">
    <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-151515?style=flat-square" alt="MIT license"></a>
  </p>
</div>

<br>

Inkdrift is a small desktop workbench for spotting visual drift in a model's SVG output. Keep a good result as the **Baseline**, run the same brief again, and inspect the **Current** frame side by side — with a local history of every attempt.

It is a canary, not a verdict. Inkdrift does not assign an IQ score, rank models, or declare a model degraded from a single drawing.

<img src="assets/brand/workspace.png" alt="Inkdrift workspace showing Baseline and Current SVG frames beside local run history" width="1000">

## A small instrument, not a benchmark

<table>
  <tr>
    <td width="33%" valign="top">
      <img src="assets/brand/icon-frames.svg" width="40" alt=""><br>
      <strong>Compare, don't score.</strong>
      <p>Explicit Baselines, synchronized zoom, SVG export, and raw responses. You inspect the evidence; Inkdrift does not invent a grade.</p>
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
| macOS Apple Silicon | `inkdrift-macos-universal` | arm64 ZIP |
| macOS Intel | `inkdrift-macos-universal` | x64 ZIP |
| Windows x64 | `inkdrift-windows-x64` | NSIS installer |

Builds are ad-hoc signed (so macOS validates the bundle structure) but are not signed with an Apple Developer ID or notarized. Only download packages from this repository's own Releases or Actions runs.

On macOS 15 and later, Gatekeeper blocks unnotarized downloads on first launch. Try opening `Inkdrift.app` once, then choose **System Settings → Privacy & Security → Open Anyway**. Alternatively, after moving `Inkdrift.app` to `/Applications`, remove the download quarantine flag:

```bash
xattr -dr com.apple.quarantine /Applications/Inkdrift.app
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

Generate once. When you get a useful reference frame, choose **Set as baseline**. Generate again later and compare.

The left sidebar keeps one persistent entry per profile under **Models**. Select different profiles and start them **concurrently**; each profile has one active generation at a time, with independent cancellation and History writes. While a model is connecting, the Current panel shows a spinner and an elapsed-time / timeout-budget bar. The bar measures time, not model completion. The top action bar is sticky so Settings and Generate/Cancel stay available while scrolling.

Every **History** record has its own delete action with confirmation. Opening a historical record compares it with the Baseline for that record's model and prompt without overwriting the brief currently being edited. Generating never replaces a Baseline automatically.

<table>
  <tr>
    <td><code>Cmd / Ctrl + Enter</code></td>
    <td>Generate a new frame</td>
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

## How it works

```text
React renderer · sandboxed, no Node integration
  │ typed IPC · no API key
Electron main
  ├─ safeStorage + local files
  └─ one Python worker per generation
       └─ nextloop==1.1.0rc1 · AgentLoop + OpenAIProvider / AnthropicProvider
            ├─ OpenAI-compatible /chat/completions (auto-fallback to /responses)
            └─ Anthropic /v1/messages
```

Each generation is one Nextloop turn with one model call, no tools, no automatic retries, and no persistent agent session. SVG output is bounded and sanitized to remove scripts, event handlers, external resources, navigation, XML doctypes/entities, and other active content.

History thumbnails read only the SVG payload, not the full raw response. The initial view renders 50 records and loads older records in batches, keeping startup work bounded as the archive grows.

### Local data

Electron stores data in the platform-specific `userData` directory:

- macOS: `~/Library/Application Support/inkdrift/`
- Windows: `%APPDATA%/inkdrift/`

`settings.json` contains encrypted credentials, never plaintext API keys. `history/` contains metadata, raw responses, and sanitized SVGs. `baselines.json` stores explicit Baseline selections. JSON writes use temporary files and atomic renames; failed run writes clean up their partial files.

## Development

Requirements: **Node.js 22+**, **pnpm 12.5.1**, **Python 3.11**.

```bash
pnpm install
python3.11 -m venv .venv
.venv/bin/python -m pip install -e 'worker[dev,build]'
# Windows: .venv/Scripts/python -m pip install -e 'worker[dev,build]'
pnpm dev
```

<details>
  <summary><strong>Checks and packaging</strong></summary>

  <br>

  ```bash
  pnpm lint
  pnpm typecheck
  pnpm build
  pnpm peers check
  .venv/bin/python -m mypy worker/src
  .venv/bin/python -m ruff check worker
  .venv/bin/python -m ruff format --check worker
  ```

  Build the desktop package for the current OS:

  ```bash
  pnpm dist
  ```

  PyInstaller does not provide a general cross-platform worker build, so macOS and Windows packages are built on their own runners. CI uploads only the final ZIP / installer, not duplicate unpacked application directories.

</details>

## Boundaries

- No quality score, LLM judge, model ranking, scheduled monitoring, or trend analysis.
- No multi-step agent, tool use, persistent Nextloop event store, web server, or account system.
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
