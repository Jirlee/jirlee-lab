<div align="center">

<img src="crates/app/assets/icon.svg" width="120" alt="A blue microphone">

# Jirlee Lab

**Speak Kurdish, and your words appear where your cursor is.**

Voice typing for Linux in Sorani, Kurmanji and English. Small, fast and offline.

[![Release](https://img.shields.io/github/v/release/Jirlee/jirlee-lab?style=flat-square&label=release&color=2f64e0)](https://github.com/Jirlee/jirlee-lab/releases/latest) [![Checks](https://img.shields.io/github/actions/workflow/status/Jirlee/jirlee-lab/ci-cd.yml?style=flat-square&branch=main&label=checks)](https://github.com/Jirlee/jirlee-lab/actions/workflows/ci-cd.yml) [![Docker Hub](https://img.shields.io/docker/v/jirleelingo/jirlee-lab?style=flat-square&sort=semver&label=docker&color=0b87ad)](https://hub.docker.com/r/jirleelingo/jirlee-lab) [![Licence](https://img.shields.io/badge/licence-GPL--3.0--or--later-0b87ad?style=flat-square)](LICENSE) [![Team Jirlee](https://img.shields.io/badge/made%20by-Team%20Jirlee-7442d6?style=flat-square)](https://jirlee.com)

**English** · [Kurdî](README.kmr.md) · [کوردی](README.ckb.md)

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/demo-en-light.webp">
  <img src="docs/demo-en-dark.webp" width="720" alt="Somebody speaks Kurmanji, the microphone turns red, and the text appears, with buttons to copy it or save it as a PDF or a text file">
</picture>

[Download](https://github.com/Jirlee/jirlee-lab/releases/latest) · [Install](#install) · [Command line](#on-the-command-line) · [Accuracy](#accuracy) · [Help us](#help-us) · [jirlee.com](https://jirlee.com)

</div>

<table>
<tr>
<td width="50%" valign="top">

**Kurmancî**

Bi kurdî biaxive û Jirlee Lab gotinên te dike nivîs, li cihê ku nîşanderê te lê ye û di her bernameyê de. Ctrl ya rastê bigire, biaxive û berde: nivîs amade ye. Ew ji kurmancî, soranî û îngilîzî fêm dike, û pelên deng û vîdyoyê jî dike nivîs an jêrnivîs. Eger navek şaş hat nivîsandin, wî carekê di dîrokê de rast bike, û ji wê û pê ve ew rast tê nivîsandin. Piştî ku model carekê hat daxistin, ew bê înternet dixebite û dengê te qet ji komputera te dernakeve. Bername belaş e û çavkaniya wê vekirî ye. [Bêtir bi kurmancî](README.kmr.md)

</td>
<td width="50%" valign="top" dir="rtl">

**سۆرانی**

بە کوردی قسە بکە و Jirlee Lab قسەکانت دەکات بە نووسین، لەو شوێنەی نیشاندەرەکەت لێیە و لە هەر بەرنامەیەکدا. ‏Ctrlی ڕاست ڕابگرە، قسە بکە و بەری بدە: دەقەکە ئامادەیە. لە سۆرانی و کورمانجی و ئینگلیزی تێدەگات، و فایلی دەنگ و ڤیدیۆش دەکات بە دەق یان ژێرنووس. ئەگەر ناوێک بە هەڵە نووسرا، یەک جار لە مێژوودا ڕاستی بکەوە و لەوە بەدوا بە دروستی دەینووسێت. دوای ئەوەی مۆدێلەکە یەک جار دابەزێنرا، بێ ئینتەرنێت کار دەکات و دەنگت هەرگیز لە کۆمپیوتەرەکەت دەرناچێت. بەرنامەکە بێبەرامبەرە و سەرچاوەکەی کراوەیە. [زیاتر بە سۆرانی](README.ckb.md)

</td>
</tr>
</table>

## What it does

| Feature | What you get |
|---|---|
| **Dictate anywhere** | Hold Right Ctrl and speak, or tap it to start and tap it again to finish. |
| **Change the language while you speak** | One press on the panel, and everything you have said is read again in the next language. |
| **Correct it once** | Fix a misheard name in the history, and with one switch it is written like that from then on. |
| **Copy it or save it** | One press copies your text, or saves it as a PDF or a text file. In the PDF, Sorani runs from right to left, and you can search it. |
| **Write down recordings** | Drag audio or video into the window. You get text, a PDF, or subtitles as SRT, VTT, LRC or JSON. |
| **Find it again** | Search the history, star what matters, and undo what you deleted by mistake. You can also switch the history off. |
| **Never talk to a silent microphone** | It tells you when no sound arrives, and the settings let you try it. |
| **Keep it private** | Your voice never leaves your computer. The internet is needed once, to download the language model. |
| **Lock your history** | It is encrypted, and the key is in the password store of your desktop. One button deletes everything you have said, together with the key. |
| **Stay off screenshots** | On X11, your words are covered when you press the Print key or open a program for screenshots. No Linux app can prevent every screenshot, so you can also choose never to show your words. |

<div align="center">

<img src="docs/panel.png" width="522" alt="The panel that floats over other windows while you speak: the microphone, the words so far, and the language">

</div>

## Install

Download the [latest release](https://github.com/Jirlee/jirlee-lab/releases/latest) for 64-bit PCs (x86-64).

**Debian 12, Ubuntu 22.04 and newer:** take the `.deb`.

```sh
sudo apt install ./jirlee-lab_*.deb
```

**Any other Linux:** unpack the `.tar.gz` and run `./install.sh`. It installs for your user only, and `./install.sh --remove` takes it away again.

> [!TIP]
> At the first start, choose your language and press the one button there is. It downloads the model once. Kurdish is 42.6 MB and brings both Sorani and Kurmanji.

### Is it the original?

Only the [releases](https://github.com/Jirlee/jirlee-lab/releases) of this repository are. Each one comes with a `.sha256` file, which holds the hash codes of the packages. Put it next to the package and run:

```sh
sha256sum --check --ignore-missing jirlee-lab_*.sha256
```

`OK` means that the file is complete and unchanged. GitHub also signs every package. With the [GitHub CLI](https://cli.github.com) you can check that yours was built here, and not by somebody else:

```sh
gh attestation verify jirlee-lab_*.deb --repo Jirlee/jirlee-lab
```

### Build it yourself

<details>
<summary>What you need, and one command</summary>

You need [Rust](https://rustup.rs) 1.95 or newer, a C compiler, and two packages:

```sh
sudo apt install libfontconfig-dev libxkbcommon-dev   # Debian and Ubuntu
packaging/build.sh                                    # writes a .deb and a .tar.gz into dist/
```

</details>

## Which desktops

| Desktop | Talk key | Text goes to |
|---|---|---|
| X11, any desktop | Right Ctrl, or another key you choose | The cursor |
| GNOME 48 or newer, KDE Plasma (Wayland) | The desktop asks you for a key | The cursor, after you allow it once |
| Sway, labwc and similar (Wayland) | Bind `jirlee-lab toggle` to a key | The clipboard |

Tested on Xfce with X11, and on labwc.

> [!NOTE]
> GNOME and KDE on Wayland have not been tested on real desktops yet. If you try one, please [tell us](https://github.com/Jirlee/jirlee-lab/issues/new/choose) how it went.

## Speed

Half an hour of speech is written down in about a minute, on a computer from 2017 and without a graphics card.

<details>
<summary>All measurements</summary>

Measured on a 4-core Intel i5-7400.

| What | Measured |
|---|---|
| Writing down a long recording | 26 to 30 times faster than it plays: 8.5 minutes take 17 seconds |
| Text after you let go of the key | 1.5 seconds, for 17 seconds of speech |
| Window opens after | 0.3 seconds |
| Waiting in the background | No processor time, 27 MB of memory |
| While you speak | About two of the four cores, 150 MB of memory |
| Size | About 10 MB as a `.deb`, plus 42.6 MB for the Kurdish model |

</details>

## Accuracy

Measured on 80 public recordings per row. Lower is better.

| Recordings | Wrong words | Wrong letters |
|---|---|---|
| Sorani, FLEURS | 29.4 % | 7.8 % |
| Sorani, Common Voice 17 | 35.7 % | 7.5 % |
| Kurmanji, Common Voice 17 | 9.1 % | 1.8 % |
| English, FLEURS | 7.3 % | 3.6 % |

> [!IMPORTANT]
> Expect to correct about one word in three in Sorani. The low share of wrong letters suggests that most of these words are nearly right.

With `-l auto` and all three languages installed, the language of a single sentence was right for 78 of 80 Kurmanji and 141 of 160 Sorani recordings.

To repeat the measurement, see [`evaluate.rs`](crates/core/examples/evaluate.rs).

## On the command line

`jirlee-cli` does the same without a window:

```sh
jirlee-cli models download ckb          # once; brings Sorani and Kurmanji
jirlee-cli transcribe talk.mp3          # Sorani, printed as text
jirlee-cli transcribe -l kmr talk.mp3   # Kurmanji
jirlee-cli transcribe -f srt film.mp4   # subtitles, written next to the film
jirlee-cli transcribe -f pdf talk.mp3   # pages to print or to send
```

<details>
<summary><b>Languages, formats and your own words</b></summary>

| Language | Code | Written in |
|---|---|---|
| Sorani (default) | `ckb` | Arabic letters |
| Kurmanji | `kmr` | Latin letters |
| English | `en` | Latin letters, needs its own model (33.4 MB) |

- **PDF, subtitles and other files:** `-f txt,pdf,srt,vtt,lrc,json`. Existing files are never overwritten.
- **Mixed languages:** `-l ckb,en` picks the language of each stretch of speech, and `-l auto` picks among all installed ones. If you know the language, name it: that is more accurate.
- **Your own words:** put names, one per line, and corrections such as `گیت هەب = GitHub` in `~/.config/jirlee-lab/words.txt`.
- **Formats:** WAV, MP3, AAC, FLAC, Vorbis, and the sound of MP4 and MKV files. Anything else, such as Opus voice messages, needs `ffmpeg`.
- **Without internet:** `jirlee-cli models import` takes model files you copied by hand.

</details>

<details>
<summary><b>In a container, with Podman or Docker</b></summary>

The [image on Docker Hub](https://hub.docker.com/r/jirleelingo/jirlee-lab) holds `jirlee-cli` with the Kurdish model inside, and needs no network once you have it:

```sh
podman pull docker.io/jirleelingo/jirlee-lab
podman run --rm --network none -v "$PWD:/work:z" docker.io/jirleelingo/jirlee-lab transcribe -f srt talk.mp3
```

- **With Docker,** add `--user "$(id -u):$(id -g)"` to `run`, so that the written files belong to you.
- **For English too,** build it yourself: `podman build -f packaging/Containerfile --build-arg MODELS="ckb en" -t jirlee-lab .`
- **What it leaves out:** `ffmpeg`, and dictation, which needs the keys, sound and windows of your desktop.

</details>

## Help us

Corrected Kurdish texts, reports from other desktops, and code are all welcome.

- [Tell us](https://github.com/Jirlee/jirlee-lab/issues/new/choose) what is wrong or missing, in Kurdish or English.
- [CONTRIBUTING.md](CONTRIBUTING.md) explains how the code is organised and how to send a change.
- [CHANGELOG.md](CHANGELOG.md) lists what is new.
- [SECURITY.md](SECURITY.md) shows how to report a weakness in private.

## More from Jirlee

- **[Jirlee Dictionary](https://jirlee.com):** Kurdish dictionary and translation.
- **[Jirlee Pad](https://pad.jirlee.com):** a writing pad with spell check for Hawrami.

## Licence and credits

Jirlee Lab is made by [Team Jirlee](https://jirlee.com) and is free software under the [GPL, version 3 or later](LICENSE). It uses [tinyasr](https://github.com/dkaraush/tinyasr), the speech engine that Telegram open-sourced. [NOTICE](NOTICE) lists the licences of everything it contains.

This project is not affiliated with or endorsed by Telegram.
