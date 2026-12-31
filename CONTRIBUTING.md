# Help with Jirlee Lab

Thank you for helping. You do not have to write code: corrected Kurdish texts and reports from GNOME, KDE and other desktops are just as useful. Open an [issue](https://github.com/Jirlee/jirlee-lab/issues/new/choose) for those, in Kurdish or English.

## Change something

Nobody can push to `main` directly, not even the maintainers. Every change arrives as a pull request:

1. Fork the repository and create a branch from `main`.
2. Make one change per pull request. For anything big, open an issue first, so that no work is wasted.
3. Run the checks below.
4. Open the pull request against `main`. GitHub runs the same checks, and a maintainer reads and merges it.

```sh
sudo apt install libfontconfig-dev libxkbcommon-dev   # Debian and Ubuntu
cargo run -p jirlee-lab                               # start the program

cargo fmt --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

## How the code is organised

| Folder | Contents |
|---|---|
| `crates/core` | Languages, models, recognition, subtitles, PDF pages, history. Knows nothing about the desktop |
| `crates/platform` | Keys, pasting, microphone, clipboard, on X11 and Wayland |
| `crates/app` | The `jirlee-lab` program: `ui/` is what you see, `src/` is what runs behind it |
| `crates/cli` | The `jirlee-cli` program |
| `vendor/tinyasr` | Telegram's speech engine |
| `packaging` | The `.deb`, the `.tar.gz` and the container image |

```mermaid
flowchart TD
    app["crates/app<br>the program"] --> core["crates/core"]
    app --> platform["crates/platform"] --> core
    cli["crates/cli<br>the command line"] --> core
    core --> engine["vendor/tinyasr"]
```

## What the interface is built with

| Part | Built with |
|---|---|
| Windows, layout, animation | [Slint](https://slint.dev) 1.19, compiled into the program |
| Drawing | Slint's software renderer, so no graphics card is needed |
| Font | Vazirmatn, which has the letters of all three languages |
| Colours | The blue, teal and violet of Jirlee. Red only says that somebody is being heard |
| Microphone and icons | Own drawings, as SVG |
| Translations | gettext files in [`crates/app/lang`](crates/app/lang) |

Everything is Rust, and there is no web browser inside.

## Good to know

- **Texts in the interface** are written in English in the `.slint` files and translated in [`crates/app/lang`](crates/app/lang). A test fails if a translation is missing or no longer used. If you do not speak Sorani or Kurmanji, ask for help in the pull request.
- **Recognition:** measure accuracy and speed with `crates/core/examples/evaluate.rs` before and after your change, also on long recordings, and write down the numbers.
- **New libraries** cost size and trust. `cargo deny check` tells you whether their licence fits.
- **`vendor/tinyasr`** is Telegram's engine. Please send changes for it [there](https://github.com/dkaraush/tinyasr) first. Never run `cargo fmt --all`, which would reformat it.

Your work is published under the [GPL, version 3 or later](LICENSE), like the rest. Please also read [how we treat each other](CODE_OF_CONDUCT.md). Weaknesses in security go to the [private form](SECURITY.md), not into an issue.
