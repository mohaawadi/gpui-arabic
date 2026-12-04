# gpui-arabic

Arabic (and other right-to-left text) for desktop apps built with [GPUI Kit](https://crates.io/crates/gpui-kit):
the caret, clicks, selection, arrows, word moves, wrapping and marks work in Arabic and in mixed
Arabic / English text. Checked on macOS.

Two parts:

- **The patched GPUI crates**: `gpui-pre/`, `gpui-pre-apple/`, `gpui-base/` are the published
  crates (gpui-pre 0.3.14, gpui-pre-apple 0.3.14, gpui-base 0.11.0) with the fixes described in
  [`patches/README.md`](patches/README.md). The differences are in `patches/*.patch`.
- **`gpui-arabic/`**: a small crate with what each app needs on top: follow the chosen keyboard,
  the direction of a text, fields and paragraphs aligned to their text.

`example/` is a window to try it (`cargo run -p gpui-arabic-example`) and a starting point for a
new app.

## Use in a new app

The fixes live inside GPUI's own crates, which `gpui-kit` asks for by name from crates.io. Only
`[patch.crates-io]` in the **app's** `Cargo.toml` (the workspace root) can replace them; Cargo
ignores that section in a library. So every app needs these lines:

```toml
[dependencies]
gpui-kit = "=0.11.0"
gpui-arabic = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.1.0" }

[patch.crates-io]
gpui-pre       = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.1.0" }
gpui-pre-apple = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.1.0" }
gpui-base      = { git = "https://github.com/mohaawadi/gpui-arabic", tag = "v0.1.0" }
```

Use the same tag on all four lines. Cargo finds each crate by its name in the repository.

At startup, after `gpui_kit::init(cx)`:

```rust
gpui_arabic::init(cx); // text areas and fields follow the chosen keyboard
```

In views:

```rust
// A single-line field aligned to what is typed; with no letter yet, to the keyboard.
// Call cx.notify() on InputEvent::Change so the alignment follows the typing.
gpui_arabic::aligned_input(&self.reply, cx)

// A paragraph aligned to its own direction.
gpui_arabic::text_block(&message.text)

// Any element: right for right-to-left.
use gpui_arabic::TextDirectionExt as _;
div().text_dir(gpui_arabic::starts_rtl(&text))
```

Text areas (`Textarea`) need nothing: each paragraph takes the direction of its first letter.

**Check** that the patch is used: `cargo tree -i gpui-pre` must show this repository, not
crates.io. The warning `Patch ... was not used in the crate graph` means the versions do not
match (see below), and the Arabic fixes are missing.

**Keep `gpui-kit = "=0.11.0"`.** The patched crates belong to that version. With a newer
gpui-kit, Cargo takes the unpatched crates from crates.io, only warns, and the Arabic bugs come
back.

**Private repository:** Cargo's built-in git does not use your GitHub login. Add to
`~/.cargo/config.toml`:

```toml
[net]
git-fetch-with-cli = true
```

## Change the fixes

Work here: `example/` uses the patched copies directly (`[patch.crates-io]` with `path` in this
repository's `Cargo.toml`). To try a change in an app before a release, point its four lines at
the local copy instead, e.g. `gpui-pre = { path = "../gpui-arabic/gpui-pre" }` and
`gpui-arabic = { path = "../gpui-arabic/gpui-arabic" }`.

Release:

1. `cargo test -p gpui-arabic` and try `cargo run -p gpui-arabic-example`.
2. `./patches/regenerate.sh`, and describe the change in `patches/README.md`.
3. Commit, `git tag v0.1.1`, `git push --follow-tags`.
4. In each app, change the tag on the four lines.

## Move to a newer GPUI Kit

1. Find the versions of `gpui-pre`, `gpui-pre-apple` and `gpui-base` the new gpui-kit asks for.
2. Download them (`https://static.crates.io/crates/<name>/<name>-<version>.crate`, a tar.gz),
   replace the three directories with them, and apply the patches from the repository root:
   `patch -p1 < patches/gpui-pre.patch` (the same for the other two); fix what does not apply.
3. Change `=0.11.0` in `gpui-arabic/Cargo.toml`, `example/Cargo.toml` and this README, build,
   check the example, regenerate the patches, release with a new minor version (`v0.2.0`).

## License

The patched crates are Apache-2.0 (`*/LICENSE-APACHE`); the changes are listed in
`patches/README.md`. The font in `example/assets/fonts` (Baloo Bhaijaan 2) is under the SIL Open
Font License (`OFL-BalooBhaijaan2.txt` next to it).
