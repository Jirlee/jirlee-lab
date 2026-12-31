# Changes

Version numbers follow [Semantic Versioning](https://semver.org).

## 0.3.0 (2026-12-31)

What you say stays yours. New in this version:

- **The history is encrypted.** The key is in the password store of your desktop. An older history is encrypted at the first start, and the readable file is deleted.
- **Delete everything I have said:** one button in the settings deletes the history, its key, and the texts in the window.
- **Your words stay off screenshots.** On X11 they are covered when you press the Print key or open a program for screenshots. No Linux app can prevent every screenshot, and on Wayland none is noticed. If your words must stay hidden, choose "Never" under "Show what I say". [What it can and cannot do](https://github.com/Jirlee/jirlee-lab/blob/main/SECURITY.md#what-it-cannot-do)

Version 0.2 cannot read the encrypted history. If you go back to it, it starts with an empty one.

**Install or update:** on Debian 12, Ubuntu 22.04 and newer, download the `.deb` and run `sudo apt install ./jirlee-lab_*.deb`. On other systems, unpack the `.tar.gz` and run `./install.sh`. Both are for x86-64 computers. If Jirlee Lab is open, quit it in the settings and start it again.

**Not tested yet:** GNOME and KDE on Wayland, on real desktops. If you try one, please [tell us](https://github.com/Jirlee/jirlee-lab/issues/new/choose) how it went.

Made by [Team Jirlee](https://jirlee.com). [Check that your copy is the original](https://github.com/Jirlee/jirlee-lab#is-it-the-original).

## 0.2.1 (2026-12-31)

Voice typing in Sorani, Kurmanji and English, on your own computer. New in this version:

- **Update while the program is open.** `install.sh` used to stop with "Text file busy".
- **A container image, ready to use:** `jirlee-cli` with the Kurdish model inside, on [Docker Hub](https://hub.docker.com/r/jirleelingo/jirlee-lab).

**Install:** on Debian 12, Ubuntu 22.04 and newer, download the `.deb` and run `sudo apt install ./jirlee-lab_*.deb`. On other systems, unpack the `.tar.gz` and run `./install.sh`. Both are for x86-64 computers.

**Not tested yet:** GNOME and KDE on Wayland, on real desktops. If you try one, please [tell us](https://github.com/Jirlee/jirlee-lab/issues/new/choose) how it went.

Made by [Team Jirlee](https://jirlee.com). [Check that your copy is the original](https://github.com/Jirlee/jirlee-lab#is-it-the-original).

## 0.2.0 (2026-12-31)

The first release. Speak Sorani, Kurmanji or English, and the text appears where your cursor is. Everything runs on your computer.

- **Dictate anywhere:** hold Right Ctrl and speak, or tap it to start and to finish.
- **Change the language while you speak:** everything you have said is read again in the next one.
- **Copy your text, or save it** as a PDF or a text file, in Sorani from right to left.
- **Write down recordings:** audio and video files become text, a PDF or subtitles.
- **Correct a name once** in the history, and it is written like that from then on.
- **Interface in Sorani, Kurmanji and English,** light and dark.
- **`jirlee-cli`** does the same on the command line.

**Install:** on Debian 12, Ubuntu 22.04 and newer, download the `.deb` and run `sudo apt install ./jirlee-lab_*.deb`. On other systems, unpack the `.tar.gz` and run `./install.sh`. Both are for x86-64 computers.

**Not tested yet:** GNOME and KDE on Wayland, on real desktops. If you try one, please [tell us](https://github.com/Jirlee/jirlee-lab/issues/new/choose) how it went.

Made by [Team Jirlee](https://jirlee.com). [Check that your copy is the original](https://github.com/Jirlee/jirlee-lab#is-it-the-original).
