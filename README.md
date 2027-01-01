# Erle

Talk into your phone, and the words are typed on your laptop, into whatever window has focus.

Everything runs on your own machines. The audio goes from the phone, or from a computer that follows
the laptop, to the laptop over your own network and no further, and is deleted once it is text.

Erle is the rewrite, in Rust, of two projects that had become one: saydesk (dictation from the
phone to the laptop) and Cairn (working on one Markdown article by voice, while walking). Erle is
Norwegian for wagtail, the small bird that walks along the path beside you.

## Where it stands

| part | state |
|---|---|
| The laptop end of dictation (`/say`, `/transcribe`, `/type`, `/bobby`, handing out the app) | in Rust, here |
| What it promises (`spec/`: the service, the document, two places writing in one note, two computers with one folder, whose words they are, what is suggested, what is said while nothing can hear it, several people on one server, updates) | checked, broken on purpose, and tried on the real service |
| The documents, the checker, the editor, undo, an assistant's tools (`crates/`) | in Rust, here |
| The laptop app | Linux. Windows: an installer that asks nothing, with the service in it, built and tried on every push (`packaging/windows`), not signed. Mac: `apps/mac`, with the editor, built and tried on every push, not signed |
| The desk of the one editor to come (`docs/blood.md`) | `crates/desk`: `erle-desk`, which alone has the key. Every line it answers is in `spec/desk-lines.txt`, tried on the real service, and what it promises is tried by killing it |
| Two computers, one folder | a computer that is not the server follows it, both ways, every note (`docs/api.md`) |
| The Android app | `apps/android`: the documents, the ring, a keyboard and a floating button. `native.sh` builds the part in Rust, before Gradle |

## What you need

On the laptop, none of it from this project: a speech recogniser with the OpenAI
`/v1/audio/transcriptions` shape, `ffmpeg`, and on Linux one of `wtype` (Wayland), `xdotool`
(X11) or `ydotool`. A Mac asks once whether Erle may type.

The "um"s, false starts and "Tuesday, no, Wednesday"s are taken out by a small model that Erle
fetches once (27 MB, from GitHub) and runs itself. It can only leave words out,
and it leaves a sentence that is not English alone ([`crates/tidy`](crates/tidy)).

A second computer that follows the laptop needs none of it. It hears with the laptop's recogniser
and reads with its editor.

## Running it

The apps are on [erle.michelli.no](https://erle.michelli.no) and under
[Releases](https://github.com/mmichelli/erle/releases/latest). From the source:

```sh
cargo build --release
export ERLE_KEY=$(target/release/erle key)   # you type it into the phone once
export ERLE_BIND=100.64.0.12                  # your VPN address
target/release/erle
```

To find documents by what they are about, in other words or another language than you type:
`ollama pull bge-m3` (1.2 GB). Without it, names, words and regular expressions are found as well as
ever. It reads your documents on this machine, or wherever `ERLE_OLLAMA` is, and keeps numbers about
them, not words, in `~/.cache/erle`.

To have it running whenever you are logged in, see `packaging/linux/erle.service`.

**Use a VPN, not port forwarding.** It listens on `127.0.0.1` unless told otherwise, and it talks
plain HTTP: over Tailscale or WireGuard the transport is already encrypted. Anywhere else, the key
and your voice would be on the wire in clear.

## Several people

```sh
erle add Kari
```

That shows a code. Kari points the phone's camera at it, or pastes the link under it where Erle on a
computer asks for the server's address. No key is typed. Once for each device; `erle add` alone is
for your own. Whoever is at the server's command line is its admin, and so is an assistant that is:
`erle help` says all of it, `erle people` who is there, and `erle remove Kari` shuts all of Kari's
devices out and leaves the notes. The server is not restarted for any of it.

Kari has their own notes, style sheet and brief to the editor, in
`~/.local/share/erle/people/Kari`, and shares the recogniser, the cleaner and the editor. A guest's
key types nothing on the server and changes none of its settings.

Whoever owns the server can read what is on its disk, and what a guest asks the editor to read goes
to the model the owner chose.

## What it promises

`spec/Erle.tla` says it exactly; `crates/service/tests/promises.rs` tries each on the real code.

1. **No key, no keys.** Without the right key nothing is written to disk, heard, typed, forwarded
   or logged. No key configured is no key, and it will not start without one.
2. **Too big is refused.** An upload over the cap never reaches the disk.
3. **One place.** Words go where the request said: typed here, back to the phone, or to the assistant.
4. **Said is not lost.** What the recogniser heard lands, whether or not the cleaner answers.
5. **Clipboard last.** Used only when no keyboard works.
6. **Nothing kept.** No recording is on disk once a request is over, however it ended. There is one
   exception: what you say into a document while nothing can hear it waits in
   `~/.local/share/erle/held` until it is text, and is then deleted (`spec/Held.tla`).
7. **Nothing written down.** The log counts words. It holds them only with `ERLE_LOG_TEXT=1`.
8. **Names your way.** `heard = spelling` lines in `~/.config/erle/names.txt` are put back before
   and after cleaning. The file is read each time, so a new name works at once.
9. **Answered in the end.** Every request gets an answer.
10. **Not into a lock.** Nothing is typed while the screen is locked; the words go to the clipboard.
    Hyprland is asked, and elsewhere logind. A desktop that does not tell logind is not noticed.

11. **Apart.** What a guest writes is in their own folder, only the owner reaches the owner's
    computer, and a key that was taken back opens nothing (`spec/People.tla`).

What it does not promise: anything once somebody else has the key, a screen that locks while a
sentence is being typed, and a recording on disk when the service is killed in the middle of one.
Run from `packaging/linux/erle.service`, that last one is covered too: while they are
heard, recordings are in a folder in memory, which systemd empties whenever the service stops.

## Settings

Each is also read under its old `SAYDESK_` name, and the phone's old `X-Saydesk-Key` header opens
the door as `X-Erle-Key` does.

| variable | default | |
|---|---|---|
| `ERLE_KEY` | *none, required* | shared secret |
| `ERLE_BIND` | `127.0.0.1` | address to listen on |
| `ERLE_URL` | | where other devices reach it, if something with https is in front, such as `https://erle.example`: what `erle add` puts in a code |
| `ERLE_PORT` | `8439` | |
| `ERLE_ASR` | `http://127.0.0.1:8732/v1/audio/transcriptions` | the recogniser |
| `ERLE_FOLDER` | *none* | the folder your documents are notes in |
| `ERLE_SERVER` | *none* | the server this computer follows, such as `https://erle.example`. Needs `ERLE_SERVER_KEY` and `ERLE_FOLDER` too |
| `ERLE_SERVER_KEY` | *none* | the key there |
| `ERLE_OLLAMA` | `http://127.0.0.1:11434/api/generate` | where ollama is, for the model below |
| `ERLE_FIND_MODEL` | `bge-m3` | the ollama model that finds documents by what they are about |
| `ERLE_EDITOR_URL` | *none* | the model that reads and suggests: any server with the OpenAI `/v1/chat/completions` shape, such as ollama (`127.0.0.1:11434`), LM Studio, `api.openai.com`, `api.mistral.ai` or `https://openrouter.ai/api/v1`. It is sent the text it reads |
| `ERLE_EDITOR_MODEL` | *none* | which model there |
| `ERLE_EDITOR_KEY` | *none* | its key, if it wants one |
| `ERLE_EDITOR` | *none* | `0` turns the editor off, whatever else is set. `1` with no `ERLE_EDITOR_URL`: see `docs/design.md` |
| `ERLE_EDITOR_BRIEF` | `Erle/Editor.md` in the folder, or `~/.config/erle/editor.md` | what the editor is told besides, in your words |
| `ERLE_TYPERS` | `wtype,xdotool` | on Linux: tried in order, then the clipboard. `ydotool` works too, but only types right on a US keyboard layout |
| `ERLE_NAMES` | `Style sheet.md` in the folder, or `~/.config/erle/names.txt` | the table of names |
| `ERLE_ASSISTANT` | *none* | where `/bobby` is passed on to, over plain HTTP |
| `ERLE_APK` | `apps/android/app/build/outputs/apk/debug/app-debug.apk` | the app handed out at `/erle.apk`, and at `/saydesk.apk` for the old app |
| `ERLE_LOG_TEXT` | `0` | log the words, while you debug your own setup |
| `ERLE_MAX_UPLOAD` | `8388608` | bytes |
| `ERLE_UPDATES` | `on` | `off` if you put in new versions yourself: see `docs/updates.md` |

## Differences from saydesk

- No TLS and no browser page: the phone end is the app, which never needed either.
- The assistant is asked over plain HTTP only.
- The names table has no default path into anybody's home folder.
- A sentence that starts with a dash is typed, not read as an option to the keyboard program.

## Checking it

```sh
cargo test --workspace
spec/check.sh /path/to/tla2tools.jar        # the promises hold
spec/mutants.py /path/to/tla2tools.jar      # and breaking one is noticed
```

## Layout

- `crates/core`: what Erle knows and decides, with no network, microphone or keyboard.
- `crates/vault`: the folder, where every document is a plain note.
- `crates/tidy`: takes the "um"s out of speech.
- `crates/service`: the laptop end, the binary `erle`.
- `crates/mcp`: what lets an assistant adjust Erle, the binary `erle-mcp`.
- `crates/phone`: the checks the phone does itself, the binary `erle-phone`.
- `crates/gtk`: the laptop app on Linux and Windows, the binary `erle-app`.
- `apps/mac`: the Mac app.
- `apps/android`: the Android app.
- `spec/`: the TLA+ specification.
- `packaging/linux`: the systemd user service, the package, and the entry for the app menu.
- `packaging/windows`: the installer.

MIT.

## The laptop app

`cargo run -p erle-app -- --folder ~/Notes` opens your documents in a native window (GTK 4). It
needs `libgtk-4-dev` and `libadwaita-1-dev`.

### Asking about some words

Select them and press Ctrl+I, then type or say what you want: "shorter", "put this last". The
answer is an offer you take or keep yours. It needs a model to ask (`ERLE_EDITOR_URL` above).

### Speaking into any program

Bind a keyboard shortcut of your desktop to:

```bash
erle-app say
```

Press it and talk. Press it again and what you said is typed where the cursor is. On Windows it
is there already: Ctrl+Alt+F8.

## Letting an assistant work in it

`erle mcp --folder ~/Notes` is a Model Context Protocol server. In Claude Code:

```
claude mcp add erle -- erle mcp --folder ~/Notes
```

An assistant connected to it can read and write your documents, teach Erle names and spellings,
and write your templates and the brief your copy editor is given. What it writes is marked as an
editor's words and not yours, each change can be undone, and a document it removes goes to
`.trash`. If you changed something after it read it, your words stay.

## Where things are

- `docs/product/` what Erle is for, the user stories and the workflows
- `docs/design.md` how it is built, and what is decided
- `docs/api.md` what the phone asks the laptop
- `design/` the design system and every screen
- `site/` the website
- `spec/` the promises, and the scripts that check them
