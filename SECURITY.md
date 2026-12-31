# Security

## Report a weakness

Please do not open an issue. Use the [private form](https://github.com/Jirlee/jirlee-lab/security/advisories/new), which only the maintainers can read. Tell us the version, what an attacker could do, and how to see it. We answer there, fix it, and name you in the release notes if you like.

The newest release is the one that gets fixes.

## What Jirlee Lab promises

- Your voice stays on your computer. Recordings of dictations are never saved.
- The only connection it makes is the download of a language model, over HTTPS. Each file is checked against a hash built into the program before it is used.
- Links such as jirlee.com open in your browser, and only when you press them.
- Our own code contains no `unsafe` Rust: the compiler refuses it.

## Is my copy the original?

Every release has hash codes and a signature from GitHub. The [README](README.md#is-it-the-original) shows how to check both.
