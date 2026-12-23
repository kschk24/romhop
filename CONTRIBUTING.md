# Contributing to romhop

Thanks for taking the time to contribute. This document explains how to report problems, set up a
development environment and get a change merged.

## Reporting bugs and requesting features

Search the [issues](../../issues) first. If nothing matches, open a new one.

For a bug, include:

- your romhop version (`romhop --version`), operating system and RomM version
- the steps to reproduce it
- what you expected and what happened instead
- relevant log output

For a feature, describe the problem you want solved before the solution. Please open an issue before
starting on a large change.

**Never include your API token, RomM server address or home directory path** in issues, pull requests,
commits or logs. Replace them with placeholders such as `romm.example.com` and `/home/user`.

## Development setup

You need [rustup](https://rustup.rs/). The Rust version is pinned in `rust-toolchain.toml`. On Linux you
also need the system libraries listed under "Install system libs" in
[`.github/workflows/rust.yml`](.github/workflows/rust.yml).

```
git clone https://github.com/kschk24/romhop.git
cd romhop
rustup toolchain install
cargo build --workspace
cargo run -p romhop -- gui --fake    # the app with fake data, no server needed
```

## Making a change

1. Fork the repository (maintainers branch directly).
2. Create a short-lived branch from an up-to-date `main`, prefixed `fix/`, `feat/`, `docs/`, `ci/` or
   `chore/`.
3. Make your change and add tests for it.
4. If users will notice the change, add a line to the `[Unreleased]` section of `CHANGELOG.md`.
5. Open a pull request against `main`.

### Guidelines

- Every use case lives in `romhop-core`. The CLI and GUI only collect input and display results.
  `scripts/check_core_rule.sh` enforces this.
- `romhop-gui` depends on `romhop-ui-model` only.
- Settings, token and cache files written by v0.1.4 must stay readable.
- Names received from the server must be sanitised before they become part of a local path.

The terms used in the code are defined in [`CONTEXT.md`](CONTEXT.md).

## Testing

Run these before you open a pull request:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
scripts/check_core_rule.sh
```

The tests need no network and no live server. To include the GUI smoke test, which opens a window:

```
ROMHOP_GUI_SMOKE=1 cargo test --workspace --test smoke
```

## Commit messages

This project uses [Conventional Commits](https://www.conventionalcommits.org/):

```
fix(core): keep cache entries written during upload
feat(gui): add a downloads queue view
```

Keep the subject short and imperative. Add a body only to explain why, when the diff does not show it.

## Pull requests

- Keep each pull request focused on one change.
- Describe what it changes and why, and link the related issue.
- The `linux` and `windows` checks must pass. Push further commits to fix failures.
- `main` accepts changes through pull requests only. It is never force-pushed.

Dependabot pull requests are reviewed and merged like any other.

## Releasing (maintainers)

`main` is always releasable. Releases are started by a maintainer and published by CI.

1. On a `chore/release-vX.Y.Z` branch, turn `[Unreleased]` in `CHANGELOG.md` into a `[vX.Y.Z]` section,
   set `version` under `[workspace.package]` in `Cargo.toml` and run `cargo check` to update
   `Cargo.lock`.
2. Merge the branch through a pull request.
3. Tag `main` and push that tag:

   ```
   git switch main && git pull
   git tag vX.Y.Z
   git push origin vX.Y.Z
   ```

CI reruns the checks, builds the AppImage, tests the upgrade from v0.1.4 and publishes the release.
Nothing is published if a step fails. A tag containing a hyphen (`v0.2.0-beta.1`) creates a
pre-release. A bad release is fixed with a new release.

## License

By contributing, you agree that your contributions are licensed under the
[GNU AGPL v3.0](LICENSE).
