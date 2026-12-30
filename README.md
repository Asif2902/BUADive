<div align="center">

<img src="assets/cursor.png" width="60" alt="">

# BUA Dive

**A Ultra Fast Computer Use Agent For Windows, built in RUST.**

**Completely free to use with your existing subscriptions.** BUA Dive adds no subscription fee or per-task charge.

Speak while it works. Change your mind mid-task. See every move.

[Get started](#install-on-windows-x64) · [How it works](#how-it-works) · [Build from source](#developer-quick-start) · [Benchmarks](#benchmarks)

<img src="assets/bua-dive-demo.gif" width="880" alt="BUA Dive performing desktop tasks in real time with Gemini Pro Helium Low">

<sub>Recorded with Gemini Pro Helium Low. The montage includes cuts, but all footage plays at real-time speed.</sub>

**[Watch the full demo on YouTube](https://youtu.be/T0ufoQ_AD7Q)**

</div>

Say **“Open YouTube and find a Rust tutorial.”** By the time you reach “and”, BUA Dive can already be opening YouTube. The next update carries the whole sentence so the agent can search in the tab it just opened. Say “actually, make it about ownership” to steer the same run.

Press **Alt+Shift+Space** to talk, or type in the companion app. **Esc** or the square on the notch stops the run.

## Bring your own subscription

Already signed in to a supported CLI? Choose it under **Settings → Providers** and use the model access you already have. BUA Dive connects to **ChatGPT via Codex, Claude Code, Antigravity, Cursor, OpenCode, Grok, Kiro and Pi**. You can switch providers without buying a separate BUA Dive plan.

Your provider’s model access, quotas and charges still apply. If you choose an OpenAI, Anthropic or Gemini API key instead, your provider bills that usage separately. Speech recognition and local desktop shortcuts run on your PC.

### Add or switch accounts

Open **Settings → Providers → + Add provider**. Choose Codex, Claude or Antigravity, name the account, then choose **Sign in**. The vendor CLI opens its own login window. Select **Default** to return to the login you already use on this PC. Each named account has a separate CLI directory, model and reasoning effort.

For an API connection, choose **OpenAI compatible**, **Anthropic** or **Gemini**. Set the model ID, endpoint and key in **Model**, then choose **Test API**. Use a trusted HTTPS endpoint for remote services. This Windows build protects saved API keys for your Windows account using [DPAPI](https://learn.microsoft.com/en-us/windows/win32/api/dpapi/nf-dpapi-cryptprotectdata). Existing plaintext keys are protected when you next save settings. If you move the configuration to another machine or account, you may need to re-enter your keys.

**Sign out** asks for confirmation. Signing out of **Default** affects other apps using that same CLI login. **Remove** forgets a named connection in BUA Dive and leaves its local CLI files in place. Sign out first if you want to disconnect the login.

## Check your connection

Settings shows the email reported by Antigravity for the selected account. After switching accounts, allow a few seconds for the CLI to confirm the change. The notch shows a short plan while a task runs. The timeline keeps the plan with the actions it led to.

If the model is slow, the notch reports the wait after six seconds. A connection error, an authentication failure and a quota limit have separate messages. Choose an available model in Settings before retrying.

## How it works

BUA Dive answers greetings, microphone checks and basic active-window questions locally. It can also operate its own title bar when you finish a clear command with the companion in front. For local actions in other applications, it checks the selected provider when there is no fresh acknowledgement. That request can add latency and count against your provider quota. For work planned by the model, its first valid plan serves as the check.

| What you ask for | What runs under the hood |
| --- | --- |
| “Can you see my screen and hear me?” | The [local recognizer](crates/buadive-core/src/quick.rs) uses the active app name and whether the request came from voice or text. Questions about screen contents still need a model. |
| “Minimize this window” | BUA Dive checks that the original window is still in front. For its own window it uses Windows controls directly. A failed focus check stops the request. |
| “Open Downloads” | The [local command router](crates/buadive-agent/src/local.rs) recognizes a clear destination and opens it locally after the model check. |
| “Select the Save button” | [Windows UI Automation](crates/buadive-uia/src/types.rs) gives the model a compact, DOM-like list of controls with short IDs, positions, state and supported actions. Rust can invoke the control directly. |
| “Wait until Uploading disappears” | [Semantic waits](crates/buadive-agent/src/executor.rs) check a specific element, value or phrase locally. The model can move on as soon as the condition is observed, without spending turns asking if the screen changed. |
| “Draw a house with a red roof” | The [agent loop](crates/buadive-agent/src/harness.rs) batches drawing commands, skips redundant checks between strokes, then sends a 360p verification frame so the model can spot and repair mistakes. |

### Three words at a time

The [voice steerer](crates/buadive-voice/src/steerer.rs) listens for partial transcripts from local speech recognition. Clear commands such as “Open Calculator” can start early. Other requests wait for the recognizer to agree on the opening words or finish the sentence. Once the task starts, BUA Dive sends the **sentence so far** about every three words. Window commands wait for the final transcript so that “close this window after saving” keeps its condition.

### Interrupt a task and come back to it

While BUA Dive is drawing a house, say **“Open Calculator.”** It pauses the drawing, handles the interruption, then checks the screen again before continuing the house. **“Make it red”** updates the drawing in place. The [task list](crates/buadive-agent/src/agenda.rs) lives in memory for the current session. Nested interruptions resume most recent first.

- **“Scratch that”** drops the active task and returns to the previous one.
- **“Don’t do the previous task”** removes the most recently paused task while keeping the current one.
- **Stop** or **Esc** cancels the run and clears paused work.

### Two ways to see change

- **Follow the controls.** [Windows focus and foreground events](crates/buadive-uia/src/watcher.rs) trigger debounced snapshots. The harness can pass a small diff to the model when the UI changes. For a specific condition, a tool can ask for `wait_for: "Save|Retry"`, `wait_gone: "Uploading"` or `watch_id: "e28"` with a baseline value.
- **Follow the pixels.** A [Rust computer-vision loop](crates/buadive-cursor/src/cv_watch.rs) samples **96 × 54** pixels, calculates brightness and Sobel edges, then compares **48 tiles**. It estimates when motion starts and settles. The comparison runs locally without a model call. For spatial tasks such as painting or navigating a 3D viewport, the planner can also receive a 240p overview and request more detail.

### Built for low-effort models

Gemini Helium (Low) is the primary tuning target. Response times vary by account and service conditions. The timeline separates model and tool durations.

The design keeps the model’s job small. It chooses a target and a sequence of tools. Rust handles coordinate resolution, input pacing, wait conditions, existing-tab switching, and change detection.

The [provider layer](crates/buadive-providers/src) keeps persistent warm sessions running for Antigravity (`agy acp`), Codex (`codex app-server`), Claude Code (`claude -p --input-format stream-json --output-format stream-json`), OpenCode (`opencode acp`), Cursor, Kiro, and streaming HTTP/2 BYOK API clients.

### Zero-stall background pre-compaction

Long sessions roll over to a fresh provider context every 10 turns so turn #50 stays just as fast as turn #1. At **turn 7 of 10 (70% full)**, BUA Dive spawns two non-blocking background jobs while the main agent keeps acting uninterrupted:

1. **Standby session pre-warm** (`~56 ms` on warm `agy acp`) so the fresh turn-10 session is already configured with zero setup delay.
2. **Watermarked sidecar pre-compaction** on a separate multiplexed ACP `sessionId` (or lock-free BYOK HTTP/2 call) that distills turns `1..7` into a compact bullet summary while turns `8..10` execute.

At turn 10, BUA Dive swaps in `[Pre-compacted summary (turns 1..W)]` plus only the verbatim delta turns `(W+1)..10` in **0 ms** (never blocking if compaction hasn't finished yet, and paying **$0** on short 1–6 turn tasks). Live `agy acp` (`gemini-helium low`) measurements showed concurrent main-turn latency stayed flat (`2304 ms` vs `2146–2450 ms` baseline) with zero stream collision and full recall of both early compacted facts and in-flight delta updates.

### When a run stalls

Productive tasks can continue beyond the former 24-turn default. BUA Dive stops after three consecutive planning turns without progress, allows one retry for malformed output, and shows provider quota notices with the reset estimate when available. A positive custom `max_steps` still sets a hard limit. Existing configurations with the old default of 24 migrate to automatic mode.

### Watch it work

The notch distinguishes **Thinking**, **Acting**, **Reading**, **Watching** and **Verifying**. A short action title fades in beneath a solid status badge. Replies carry the local time they arrived. The click-through cursor follows drags and strokes and labels shortcuts, scrolling and launches. Rendering runs on a separate thread, so input never waits for a glide to finish.

Try **“Show me where Report.pdf is”** or **“Where is ‘payment due’ written?”** A single matching visible control or line of text gets a click-through outline and label. If the match is unclear, the agent can inspect the screen or ask you to narrow it down.

Open the companion timeline to inspect the utterance, steering updates, UI snapshots, tool calls, results and timings. The header shows the latest command. When speech timing is available, it measures the gap from the last detected speech to dispatch or reply. The sidebar totals active time across the conversation. The JSON export keeps the latest command’s metrics separate from cumulative time and model calls.

## Install on Windows x64

If you have the optimized local build, open `artifacts\buadive.exe` directly. On a fresh profile, choose **Install Nemotron** for English or **Continue with text**. The optional `voice-cache` folder beside the executable holds the speech downloads. Installation verifies the size and SHA-256 of each file and uses the original download source when a file is missing or fails verification. Voice runs from the per-user installation folder. Portable copies check for updates only when you ask. Installing an upstream release opens a separate build that may lack local changes.

### Installing a published release

1. Download **BUA-Dive-Setup.exe** from [Releases](https://github.com/AliSharjeell/BUADive/releases) when available, or [build from source](#developer-quick-start). Quit any earlier instance first, from the tray icon if its window is closed.
2. Open the installer. It copies the app to `%LOCALAPPDATA%\Programs\BUA Dive`, adds **BUA Dive** to Start and opens the welcome screen. The installed app runs without a Rust toolchain.
3. Install the offered speech model or choose **Continue with text**. This build defaults to [Nemotron Speech Streaming English 0.6B Q8_0](https://huggingface.co/handy-computer/nemotron-speech-streaming-en-0.6b-gguf) on a new profile. The full download is about 731 MiB, including Silero VAD to detect when you start and stop speaking. Setup verifies SHA-256 hashes for both models, transcribe.cpp and ONNX Runtime before installing them in `%LOCALAPPDATA%\BUADive-Computer\voice-0.6`.
4. Choose one provider and sign in using its own interface. Onboarding offers Codex and Antigravity. **Settings → Providers** also offers Claude Code, OpenCode and setup guides for other tools. The install buttons use Windows Package Manager and accept its package and source agreements. Windows may ask to approve runtime dependencies. If WinGet is missing, install Microsoft App Installer when prompted, then retry. For direct API access, enter your key in **Controls** and select a matching model. Keys are saved in the local configuration file.

Speech recognition runs locally. Model-based commands send the transcript, relevant screen context and requested screenshots to the selected provider. The agent can interact with desktop apps and run commands under your account. Keep `%APPDATA%\BUADive-Computer` private. The latest trace in `logs\latest-trace.md` can contain commands, screen text and results. Review traces before sharing them. The installer is unsigned.

### Choose a speech model

Open **Settings → Voice → Speech model**. All three choices transcribe on your PC. Selecting a speech model leaves your task provider unchanged. Installed models can be selected again without downloading them. With the speech runtime installed, BUA Dive only needs to download the selected model to `%LOCALAPPDATA%\BUADive-Computer\models`.

- **Nemotron** streams English speech. The model is about 696 MiB and uses the [NVIDIA Open Model License](https://www.nvidia.com/en-us/agreements/enterprise-software/nvidia-open-model-license/).
- **Moonshine Medium** is a smaller English option at about 282 MiB.
- [**GigaAM v4**](https://huggingface.co/handy-computer/gigaam-v4-e2e-rnnt-gguf) supports Russian and English (243 MiB, MIT). Local commands include “Стоп”, “Прокрути вниз”, “Закрой вкладку” and “Открой калькулятор”. The provider receives your original words.

## Using BUA Dive

- **Settings → Voice → Prefer GPU for speech** uses Vulkan when available. New profiles prefer the GPU and existing CPU choices stay in effect. Speech recognition falls back to the CPU if GPU initialization or the silent startup check fails. Switch the setting off to keep the GPU free for other apps. The same speech model, steering intervals and speech detection threshold are used on both paths.
- Press **Alt+Shift+Space** to toggle listening. Change it in **Settings → Controls** and click **Save**. Try `Ctrl+Shift+K`. If Windows rejects the shortcut, the current binding stays active. Right-click the tray icon to open or quit the app.
- To keep the top notch off screen, turn on **Settings → Controls → Hide notch**. Shortcuts, the tray icon and **Esc** still work. Replies appear in the app's timeline.
- To keep BUA Dive running when you close its window, turn on **Settings → Controls → Close to tray**. Both settings are off by default.
- Launching BUA Dive while it is already running shows the running window instead of starting a second copy.
- Listening continues across pauses. One mic session shares a timeline until Stop, a session change or a provider switch. Muting leaves the task running. Use **Stop** on the notch or **Esc** to cancel the task.
- The agent cursor is a visual overlay. UI Automation can activate controls directly. Native clicks, scrolling, drawing and dragging can temporarily move the Windows pointer. Keyboard shortcuts and fallback typing use desktop focus. Avoid competing input during a gesture.
- The microphone button and keyboard shortcut can start a cold provider process. Turning on the mic by itself sends no model prompt. If BUA Dive cannot find your provider, use **Settings → Model** to choose one you have set up.
- Try “Are you here?” or “Minimize this window.” Keep the intended window active while speaking. “Close down” asks which window you mean. “Close this window” sends a normal close request and leaves any save prompt for you.
- In a portable copy, **Settings → Updates → Check now** checks release information only. Choose **Download upstream version** to download it, then **Install upstream version and restart** to open the separate installation. Quitting the portable app discards a staged download. Installed copies check at launch and every six hours, then apply a verified release on normal exit or when you choose **Install and restart**. Both paths require a matching GitHub SHA-256 digest.
- To remove the app, exit it and delete the per-user installation folder and Start menu shortcut. Your settings in `%APPDATA%\BUADive-Computer` and optional local speech files are separate.

## Workspace Crates

| Crate | Purpose |
| --- | --- |
| `buadive-core` | Shared types, persistent `%APPDATA%\BUADive-Computer\config.json`, `SteeringHub`, structured `TraceStore` + Markdown/JSON export |
| `buadive-uia` | Native Windows UI Automation (UIA) DOM extractor, live browser tab discovery/switching (Dia, Chrome, Edge, Brave, Firefox), Chromium/Electron accessibility wake-up, bounded modal-safe pattern executor, and live event watcher |
| `buadive-cursor` | Win32 cursor overlay, native input, screen annotation, clipboard, app discovery, screenshots and visual change detection |
| `buadive-providers` | Persistent warm sessions for ACP (`agy acp`, `opencode acp`, Cursor, Kiro), `codex app-server`, Claude `stream-json`, streaming HTTP/2 BYOK clients, full BYOS CLI discovery, and balanced-brace JSON decision parser |
| `buadive-voice` | WASAPI microphone capture via `cpal`, Silero speech detection, local Nemotron, Moonshine or GigaAM recognition via `transcribe.dll`, and live steering roughly every three words |
| `buadive-agent` | OpenBUA-inspired DOM-first computer-use agent loop, mid-flight steering merger, recovery guardrails, and out-of-process Win32 sandbox test target |
| `buadive-app` | Dynamic Notch overlay, system tray, global hotkey (`Alt+Shift+Space`), full Companion Observability App, and CLI benchmark runner |

## Developer quick start

```powershell
# Build with the MSVC Rust toolchain and Windows SDK
cargo build --locked --release --workspace

# Launch BUA Dive with the notch, tray and companion app
.\target\release\buadive.exe

# Benchmark generated audio, text, overlay and timeline data without using the desktop or network
cargo run --locked --release -p buadive-app --example local_perf

# Use a disposable desktop for these tests. Some send real wheel and Escape input.
cargo test --locked --workspace
.\target\release\buadive.exe test-suite --mode native

# Smoke-test the overlay on an interactive desktop without injecting input
cargo test --locked -p buadive-cursor --test overlay -- --ignored

# Run a live Windows task from CLI with full Markdown trace
.\target\release\buadive.exe run "Open Calculator and compute 57 * 8" --model gemini-helium --effort low

# Simulate live 3-word mid-flight voice steering
.\target\release\buadive.exe run "open youtube and" --steer-after "find a Rust tutorial" --steer-delay-ms 1200 --model gemini-helium --effort low

# Inspect foreground UIA DOM & token count
.\target\release\buadive.exe uia-dump

# Probe all installed BYOS subscription CLIs & discover live models
.\target\release\buadive.exe providers --discover

# Check the configured speech model and feed a short audio buffer
.\target\release\buadive.exe test-stt

# Render headless PNG screenshots of the Rune Companion UI (`timeline`, `models`, `tests`)
.\target\release\buadive.exe snap --out timeline.png --tab timeline
.\target\release\buadive.exe snap --out notch.png --tab notch
```

### Building with MinGW on Windows x64

With the pinned GNU Rust toolchain, MinGW-w64 GCC and `windres` available, this command builds the portable executable in `target\release`. Limiting parallel compilation reduces peak memory use on laptops. The explicit toolchain name leaves your Rust default unchanged.

```powershell
cargo +1.99.1-x86_64-pc-windows-gnu build --locked --release -j 2 -p buadive-app --bin buadive
```

## Packaging and releases

Run `.\scripts\package.ps1` from the repository root to create `target\release\BUA-Dive-Setup.exe`. Keep that filename when distributing it. Running `buadive.exe` directly starts the portable version.

For a stable release, update the workspace version and lockfile, push to main, then run [Publish BUA Dive for Windows](https://github.com/AliSharjeell/BUADive/actions/workflows/windows-release.yml) from main. This manual workflow tests the workspace, builds the installer and creates a GitHub release tagged with the executable version. Pushing commits alone does not publish anything. The public updater needs a stable release with that exact asset name and GitHub's SHA-256 digest. A private repository or an empty release list shows “No public release yet”.

## Benchmarks

A few individual Windows runs from development, measured by the agent trace. All three took **zero model turns**. Launch times end when Windows accepts the command, so browser rendering and network time can come afterward.

| Request | Local action | Recorded run |
| --- | --- | ---: |
| “Can you scroll down?” | Wheel input | **12 ms** |
| “Open my file explorer and go to downloads” | Folder launch | **60 ms** |
| “But can you open LinkedIn” | URL launch | **507 ms** |

### Earlier component and model runs

The following Windows 11 measurements predate 0.2.0 and used Antigravity with Gemini Helium Low for model tasks. End-to-end times include provider latency. The component timings show where the local work fits into each run. Reproduce a task with the CLI above and compare the trace on your machine.

| Benchmark | Turns | Duration | Notes |
| --- | --- | --- | --- |
| UIA DOM Extraction (`uia-dump`) | — | `37–70 ms` | `~178` tokens compact prompt |
| Moonshine Medium Streaming Q8_0 (`transcribe.cpp 0.6.0`) | N/A | `652 ms` load | Single CPU run of `test-stt`. ABI check and 100 ms PCM feed passed. This measures model loading, not transcription latency. |
| Live Windows Calculator (`57 * 8 = 456`) | `2` | `11.7 s` (cold ACP) / `1.0 s` exec | Batched Clear + `57*8` + Enter, live UIA DOM diff verified |
| Live 3-Word Mid-Flight Steer (`"open youtube and"` → `"go to mrbeast"`) | `3` | `16.6 s` | Chromium UIA wake-up on `Dia.exe`, pivoted mid-flight to `@MrBeast/videos` |
| Live Notepad Launch & Typing | `2` | `21.8 s` | Speculative 3-action batch (`open_app` + `wait` + `type_text`), verified via UIA event watcher |
| Live `list_apps` + `list_files` + `480p` Screenshot | `2` | `24.1 s` | `list_apps` `0ms`, `list_files` `1ms`, `480p` `PrintWindow` `197ms` (`88 KB`), visually read by `Gemini Helium Low` |
