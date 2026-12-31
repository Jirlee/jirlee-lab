# Security

## Report a weakness

Please do not open an issue. Use the [private form](https://github.com/Jirlee/jirlee-lab/security/advisories/new), which only the maintainers can read. Tell us the version, what an attacker could do, and how to see it. We answer there, fix it, and name you in the release notes if you like.

The newest release is the one that gets fixes.

## What Jirlee Lab promises

- Your voice stays on your computer. Recordings of dictations are never saved.
- The only connection it makes is the download of a language model, over HTTPS. Each file is checked against a hash built into the program before it is used.
- Links such as jirlee.com open in your browser, and only when you press them.
- The history is encrypted (ChaCha20-Poly1305). Its key is in the password store of your desktop. If there is no store, the key is in a file that only your account may read.
- "Delete everything I have said" in the settings deletes the history, its key, and the texts in the window.
- Our own code contains no `unsafe` Rust: the compiler refuses it.

## What it cannot do

- **Protect you from programs that run under your own account.** They can ask the password store for the key as well. The encryption protects a stolen disk or a copied backup, if your desktop locks the password store with your password. A key in a file does not.
- **Encrypt what you share.** Your settings, your own words, and the files you save are ordinary files. A text that was pasted belongs to the other program, and a clipboard manager may keep a copy.
- **Prevent every screenshot.** No Linux app can. On X11, Jirlee Lab covers your words at the Print key and when it sees a known program for screenshots. On a slow desktop the screenshot can be faster, and commands without a window are not noticed. On Wayland it notices nothing. Choose "Never" under "Show what I say" if your words must stay hidden: then the small window never shows them, and the main window only does so under the mouse.

## Is my copy the original?

Every release has hash codes and a signature from GitHub. The [README](README.md#is-it-the-original) shows how to check both.
