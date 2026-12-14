# gpui-arabic

Arabic (and other right-to-left text) for desktop apps built with [GPUI Kit](https://crates.io/crates/gpui-kit):
the caret, clicks, selection, arrows, word moves, wrapping and marks work in Arabic and in mixed
Arabic / English text. Checked on macOS.

Two parts:

- **The patched GPUI crates**: `gpui/`, `gpui_platform_apple/`, `gpui-base/` are the published
  crates (gpui 0.3.0, gpui_platform_apple 0.3.0, gpui-base 1.0.0) with the fixes described in
  [`patches/README.md`](patches/README.md). The differences are in `patches/*.patch`.
- **`gpui-arabic/`**: a small crate with what each app needs on top: follow the chosen keyboard,
  the direction of a text, fields and paragraphs aligned to their text.

`example/` is a window to try it (`cargo run -p gpui-arabic-example`) and a starting point for a
new app.

## Platforms

| | macOS | Linux | Browser | Windows |
| --- | --- | --- | --- | --- |
| builds (`.github/workflows/platforms.yml`) | yes | yes | yes | yes |
| text engine | CoreText | cosmic-text | cosmic-text | DirectWrite |
| Arabic checks (`checks/`) | yes | `cosmic`, on the CI runner | `cosmic`; by hand in Chrome | not yet |
| keyboard detection (`gpui_arabic::init`) | yes | no: left to right | no: left to right | no: left to right |

cosmic-text lists a right-to-left line's glyphs from right to left, CoreText from left to right;
the patched `gpui` turns the first into the second, so the same fixes hold
(`patches/README.md`). In the browser the keys follow the system it runs on: on a Mac
Option+Left/Right by word and Cmd+C/V, as in a Mac app (GPUI Kit alone gives the browser those
of Linux and Windows; the patched `gpui-base` adds the Mac's).

### In the browser

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked   # the wasm-bindgen in Cargo.lock
./example/web/serve.sh            # build and serve on http://127.0.0.1:8765 (--release: 26 MB, not 130)
```

An app for the browser takes gpui-kit without its default `web-threads`, which needs nightly
Rust, and starts from `#[wasm_bindgen(start)]` instead of `main` (see `example/Cargo.toml`,
`example/src/main.rs`). The feature `gpui-pre` kept its name in gpui-kit 1.0; it selects the
official GPUI:

```toml
[target.'cfg(target_family = "wasm")'.dependencies]
gpui-kit = { version = "=1.0.0", default-features = false, features = ["gpui-pre", "component"] }
wasm-bindgen = "0.2"
```

## Use in a new app

The fixes live inside GPUI's own crates, which `gpui-kit` asks for by name from crates.io. Only
`[patch.crates-io]` in the **app's** `Cargo.toml` (the workspace root) can replace them; Cargo
ignores that section in a library. So every app needs these lines:

```toml
[dependencies]
gpui-kit = "=1.0.0"
gpui-arabic = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.4.0" }

[patch.crates-io]
gpui                = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.4.0" }
gpui_platform_apple = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.4.0" }
gpui-base           = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.4.0" }
```

Use the same tag on all four lines. Cargo finds each crate by its name in the repository.
Each release belongs to one gpui-kit: `v0.1.0` to 0.11.0, `v0.2.0` to 0.12.0, `v0.3.0` to
0.13.0, `v0.4.0` to 1.0.0.

From 0.13 to 1.0: gpui-kit 1.0 uses the official GPUI (`gpui`, `gpui_platform_apple`) instead
of `gpui-pre` and `gpui-pre-apple`, so the two `[patch]` lines take the new names. With the old
names Cargo warns `Patch ... was not used` and the Arabic fixes are missing.

`gpui-arabic` turns on gpui-kit's `component` feature (inputs, labels), which is not a default
since gpui-kit 0.12. gpui-kit 0.12 needs a newer Rust than 1.98 (1.100.1 works):
`rustup update stable`, or a `rust-toolchain.toml` in the app like this repository's.

At startup, after `gpui_kit::init(cx)`:

```rust
gpui_arabic::init(cx); // text areas and fields follow the chosen keyboard
```

In views:

```rust
// A single-line field aligned to what is typed; while empty, to its placeholder (an Arabic
// hint at the right); with no letter in either, to the keyboard.
// Call cx.notify() on InputEvent::Change so the alignment follows the typing.
gpui_arabic::aligned_input(&self.reply, cx)

// Once, after building the field's state: its placeholder only while it is not focused, so
// the caret does not stand next to a hint that reads the other way.
gpui_arabic::hide_placeholder_on_focus(&reply, window, cx);

// A paragraph aligned to its own direction.
gpui_arabic::text_block(&message.text)

// Any element: right for right-to-left.
use gpui_arabic::TextDirectionExt as _;
div().text_dir(gpui_arabic::starts_rtl(&text))
```

Text areas (`Textarea`) need nothing: each paragraph takes the direction of its first letter.

**Check** that the patch is used: `cargo tree -i gpui` must show this repository, not
crates.io. The warning `Patch ... was not used in the crate graph` means the versions do not
match (see below), and the Arabic fixes are missing.

**Keep `gpui-kit = "=1.0.0"`.** The patched crates belong to that version. With a newer
gpui-kit, Cargo takes the unpatched crates from crates.io, only warns, and the Arabic bugs come
back.

The repository is public: Cargo fetches it with no login. (For a private fork, Cargo needs
`git-fetch-with-cli = true` under `[net]` in `~/.cargo/config.toml` to use your git login.)

## Change the fixes

Work here: `example/` uses the patched copies directly (`[patch.crates-io]` with `path` in this
repository's `Cargo.toml`). To try a change in an app before a release, point its four lines at
the local copy instead, e.g. `gpui = { path = "../gpui-arabic/gpui" }` and
`gpui-arabic = { path = "../gpui-arabic/gpui-arabic" }`.

Release:

1. `cargo run -p arabic-checks` (all must pass), `cargo test -p gpui-arabic`, and try
   `cargo run -p gpui-arabic-example`.
2. `./patches/regenerate.sh`, and describe the change in `patches/README.md`.
3. Commit, tag (`v0.2.1` for a fix on the same gpui-kit; a new gpui-kit gets a new minor,
   `v0.3.0`), `git push --follow-tags`.
4. In each app, change the tag on the four lines.

## Arabic checks

`checks/` (`cargo run -p arabic-checks`) tests what a user sees, with real text shaping and a
test window, nothing on screen: CoreText on macOS, cosmic-text (Linux, the browser) with
`cargo run -p arabic-checks -- cosmic` and on other systems. The checks: the caret, clicks,
digits and marks in Arabic text, the height of tanween, a trailing space, Left/Right across
mixed Arabic / English text, Alt+Right by word, double-click on a word, Shift+Left. With `cargo run -p arabic-checks -- real` (macOS) they click in a real window
instead, through GPUI Kit's driver: a window shows for a few seconds, clicks sweep across
Arabic fields, and each click is checked by where a typed marker lands. Each prints
`CHECK <id> pass|fail`. They use only
API the published crates have too, so they also run without the patches: there they fail, one
for each bug the patches fix (`patches/README.md`, "Checks").

## Move to a newer GPUI Kit: `./upgrade.sh`

GPUI Kit publishes a version every week or so, and each needs its own patched crates.

```sh
./upgrade.sh                  # the newest gpui-kit: what changed for Arabic (changes nothing)
./upgrade.sh check 1.1.0      # the same for a given version
./upgrade.sh apply 1.1.0      # move this repository to it
```

`check` says, for that version:

1. which `gpui`, `gpui_platform_apple` and `gpui-base` it brings;
2. **whether upstream has fixed Arabic**: the Arabic checks against the crates as published,
   without the patches. A check that passes there is printed `FIXED UPSTREAM`: that patch is no
   longer needed (exit code 3). When all pass, GPUI handles Arabic and this repository is down
   to the `gpui-arabic` helpers;
3. whether each file of `patches/*.patch` applies, conflicts, or is already in the published
   code word for word;
4. whether all checks pass with the patches applied.

`apply` replaces the three crates by the published ones, applies the patches and, unless some
part conflicts (left as `*.rej` to redo by hand, then `./upgrade.sh finish 1.1.0`), updates the
version pins here, builds, runs the checks, writes the patches again and prints the release
commands. It needs a clean working tree.

A newer GPUI may need a newer Rust; the script says so. Then raise `rust-toolchain.toml` (this
repository's Rust), or try one first with `RUSTUP_TOOLCHAIN=<version> ./upgrade.sh ...`. Its
builds go to `target/upgrade/` (about 2.5 GB, without debug info).

### Every week on GitHub

`.github/workflows/upstream.yml` runs `./upgrade.sh check` on a macOS runner every Tuesday
(GPUI Kit publishes on Mondays), and by hand from Actions > Upstream check > Run workflow:

- a new gpui-kit whose patches apply and pass all checks: a **pull request** with the upgrade,
  made by `./upgrade.sh apply`. Merge it, then push the tag it names;
- a conflict, a failing check, a newer Rust needed, or an Arabic fix now upstream: an **issue**
  with the report (GitHub e-mails it);
- otherwise nothing; each run's report is in its summary.

GitHub turns scheduled workflows off after 60 days without a commit in a public repository
(it e-mails before; one click turns it back on).

## License

The patched crates are Apache-2.0 (`*/LICENSE-APACHE`); the changes are listed in
`patches/README.md`. The font in `example/assets/fonts` (Baloo Bhaijaan 2) is under the SIL Open
Font License (`OFL-BalooBhaijaan2.txt` next to it).
