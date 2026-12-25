# Working on this Horizon native mod

> **Build/test is hosted only:** use `ports/tools/gh-slice.sh` (`test/github-actions-<mod>`);
> the workflow runs fmt/clippy/test, package x2 + check/fits + e2e and uploads `hmod-package-<runid>`;
> `mirror` deploys the `.hmod`. Do not run local cargo/build/test/e2e; see `../_shared/github-actions-pipeline.md`.

This is a **flat SDK package** (mod API 0.2): `horizon-mod.toml` + `Cargo.toml` + `src/lib.rs`
(`impl mod_api::Hooks`) + `src/runtime.rs` (the pure rules and their tests) + `assets/` + `data/`.
Horizon retired the `.hnmod` container in the mod-API merge (#16941), so there is no
`compatibility.json`, `mixins/<id>/`, `horizon-mixin.toml`, plan/injection schema or
`rust-toolchain.toml` here, and none of them should be recreated. The retired tree is under
`../_shared/evidence/bhc/retired-hnmod-0.1.0/` for reading only.

- `src/runtime.rs` carries the retired bundle's `runtime.rs` rules unchanged — same fields,
  defaults, values and 41 tests. It differs from that file in its local `Config`'s 2026-11-20
  rename to `ServerConfig` (so `uses.json` stops recording it as the SDK `type:Config`), and in
  two comments added on 2026-11-21 (the `mob_drops` field doc and the conf's rule hint); current
  SHA-256 `a854a786…`, earlier `f7cc16dd…`. The behaviour rules live there, `src/lib.rs` only
  converts SDK types to theirs. New rule → a test in `runtime.rs`; new glue → a private fn and a
  test in `lib.rs`.

- Only the API the SDK publishes: `cargo horizon-mod hooks <text>` (or
  `../_shared/sdk/0a875da/surface.json`) finds the exact method; never guess a name, and record an
  API gap in `notes.md` instead of faking one. `use_duration`/`use_animation` are `ItemPart`
  methods, not global hooks.

- The delivered package is `bhc.hmod` **in the port root**, never in `target/`; `LICENSE` and
  `LICENSE-NOTICE.md` travel inside it.

- Keep the port separate from Horizon and horizon-mixins; never modify the pin checkouts, never
  commit binaries, exported sources or Minecraft assets, and never put Mojang files in the tree.

- `python3 ports/tools/check-skills.py --notes ports/bhc` must stay green, and `notes.md`
  records every claim with its command and output.
