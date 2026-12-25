# Releasing

A `v*` tag runs `.github/workflows/release.yml`. It makes a draft GitHub
release, attaches the app and the CLI for each platform, and publishes it
once every build passed. A failed build leaves it a draft.

## What a release contains

| Platform | Runner | App bundles | CLI |
|---|---|---|---|
| macOS, Apple silicon | `macos-latest` | `zootr-nx-macos-arm64.dmg`, `.app.tar.gz` (the updater's) | `zootr-macos-arm64.tar.gz` |
| Windows, x86_64 | `windows-latest` | `zootr-nx-windows-x86_64-setup.exe` (NSIS), `.msi` | `zootr-windows-x86_64.zip` |
| Linux, x86_64 | `ubuntu-24.04` | `zootr-nx-linux-x86_64.AppImage`, `.deb`, `.rpm` | `zootr-linux-x86_64.tar.gz` |

The app is built by `tauri-apps/tauri-action`, with every bundle Tauri makes
for the platform (`bundle.targets` is `"all"`). File names leave out the
version, so `releases/latest/download/NAME` always finds the newest (the
README links them). The draft gets `latest.json`, the feed installed apps
read, which carries each update's signature (see "Updater key"). The
CLI is the `zootr` binary from `crates/zootr-cli`, built after the app with
`cargo build --release -p zootr-cli -p zootr-app --bin zootr --no-default-features`
so it reuses the app's compiled crates and leaves out the developer commands.
On macOS it gets an ad-hoc signature with `crates/zootr-cli/live.entitlements`,
like `make zootr` does, so `zootr ap connect` can read the running game.

## Cutting a release

Commit messages pick the version, and `CHANGELOG.md` writes itself.
`.github/workflows/release-pr.yml` does both, with `cliff.toml`.

1. Merge PRs into `main` as usual. Their commits' conventional types
   decide the next version: a `feat` bumps the minor, a `fix` or `perf` the
   patch (`features_always_bump_minor` in `cliff.toml`, while the version
   is 0.x).
2. After each merge the workflow opens or updates one PR, `chore(release):
   vX.Y.Z`, on the `release` branch. It bumps `version` in the root
   `Cargo.toml` (every crate inherits it, and the app's bundles take it
   from the app crate) and `world_version` in `ap/znx/archipelago.json`,
   and prepends the version's section to `CHANGELOG.md`. CI doesn't run
   on it yet: its checks stay empty until a release is wanted.
3. When it's time for a release, switch on auto-merge on the release PR
   (merge commit). Two things first:
   - No `chore(ap): export the world` PR is open: `dump.yml` opens one
     after merges that change the AP world, and a release before it
     lands ships a stale world.
   - No `main-red` issue is open: one means a run on main failed and
     hasn't passed since.
   - If `AP_COMPAT` (`crates/zootr-seed/src/ap_seed/mod.rs`) went up since the
     last release, say so in the release PR's changelog section: AP games
     in progress can't carry on across it. The notes' last line, hidden,
     names the contract (`.github/scripts/ap-compat-line.sh`), and the
     app's update notice warns from it.

   The switch starts CI on the PR (`workflow_dispatch`, about 7 min),
   and green checks merge it. A merge to `main` in the meantime
   refreshes the PR and starts its CI again, with auto-merge still on.
   If no checks start, run the CI workflow by hand on the `release`
   branch, from the Actions tab. If the PR still reads blocked with
   every check green, its `pull_request` CI run is held for approval
   (the release branch is pushed by GITHUB_TOKEN): the dispatch's checks
   don't count for the merge, so approve the held run
   (`gh api -X POST repos/OWNER/REPO/actions/runs/ID/approve`). The merge tags `vX.Y.Z` and calls
   `release.yml` with the tag, which builds every platform into a draft
   with the changelog section as its notes.
4. Each platform builds on its own, and a failed one doesn't stop the
   others.
5. Once every build passed, the Publish job checks that `latest.json`
   lists every platform at the tag's version
   (`.github/scripts/draft-ready.sh`) and publishes the draft as the
   latest release. Nothing to do by hand.
6. Refresh `crates/zootr-ap/src/testdata/released.json`, which the
   `ap::released` test holds the world's ids to: each check's name from
   `world.json` and each item's name and class from `items.json`, as the
   tag has them (`git show vX.Y.Z:ap/znx/data/...`), and its `compat`
   from `world.json`. `zootr ap compat --write` asks for a bump only past
   that one, so a release bumps `AP_COMPAT` once.

Publishing is what tells running copies of the app. Each one asks GitHub
for the latest release at launch and every 6 hours, and shows its notes
in the sidebar. A draft or a release marked as a prerelease never shows
to a stable copy (nightlies, below, are prereleases).

Its popover also offers "Install & restart" once the release's
`latest.json` lists the player's platform. The app downloads the update,
checks its signature, installs it and comes back up on the new version.
Releases before 0.5.0 have no `latest.json`, so copies older than that
update by hand once.

### What the changelog keeps

`Added` for `feat`, `Fixed` for `fix`, `Faster` for `perf`. Everything else
stays out: merge commits, `chore`, `refactor`, `test`, `docs`, `ci`, and the
dev-only scopes `sweep`, `probe` and `play`. Players read it in the app, so
a new dev-only scope belongs in `cliff.toml`'s skip list.

To see what the next release would say, with git-cliff installed:

```sh
git cliff --bumped-version
git cliff --unreleased --tag "$(git cliff --bumped-version)"
```

## When something goes wrong

- A failed build: the release stays a draft. Fix it on `main`, then
  rerun the failed jobs from the Actions page. The rerun finds the draft
  the first run made, replaces the assets it uploads, and publishes it
  once every build passed.
- A bad tag: delete the release, then the tag. The next push to `main` tags
  the version again, since it has no tag.

  ```sh
  git push origin :refs/tags/v0.2.0
  git tag -d v0.2.0
  ```

- The workflow is down: bump `version` in the root `Cargo.toml`, run
  `cargo update --workspace`, prepend the section with
  `git cliff --unreleased --tag vX.Y.Z --prepend CHANGELOG.md`, commit as
  `chore(release): vX.Y.Z`, then tag and push the tag by hand. A pushed tag
  runs `release.yml` on its own.

## Nightly builds

`.github/workflows/nightly.yml` publishes `main` every night at 08:00 UTC
as one rolling prerelease, tagged `nightly`. Nothing to do by hand.

- A scheduled run skips a night when `nightly` already sits on main's
  HEAD. A run by hand from the Actions tab always builds (on `main` only).
- The version is the next release's plus `-nightly.YYYYMMDD.HHMM`, e.g.
  `0.21.0-nightly.20261130.800`. It's set in the build alone, never
  committed. The AP world keeps the last release's `world_version`.
- It builds through `release.yml` (its `version` input) into a draft
  tagged `nightly-next`. Only when every build passed and `latest.json`
  lists all three platforms does it delete last night's release and
  publish the draft as `nightly`. A failed night leaves last night's live
  and the draft waiting: rerun the failed job, or let the next night
  replace it.
- Beside the build, its `Sweep the dump tests` job starts the dump
  tests' sweep on main (`dump.yml` with `sweep`: every dump test, each
  timed, and derive's ignored ones) and waits for it. Publishing needs it
  green, so a red test or a dump runner that is down means no nightly
  that night. The sweep's own red run opens the `main-red` issue that
  names the tests. Rerunning the job starts a new sweep.
- Nightlies leave out the bundles that refuse a prerelease version:
  the MSI on Windows (WiX wants a number) and the `.rpm` on Linux (rpm
  allows no `-`). Windows gets NSIS, Linux the AppImage and `.deb`.
- A nightly copy knows it's one from its version (`nightly` in
  `app/src-tauri/src/lib.rs`). It reads
  `releases/download/nightly/latest.json` for installs and the `nightly`
  release for its notice, so it never offers a stable release, and a
  stable copy never offers a nightly.
- Changing channels means installing the other channel's build by hand.
  Both share the app identifier, so one replaces the other. On Windows,
  uninstall a stable MSI install before installing a nightly.

## App identifier

`identifier` in `app/src-tauri/tauri.conf.json` is
`io.github.turtiesocks.zootr-nx`. It's the macOS bundle ID, and Tauri keeps
the webview's data in a folder named after it, which holds the theme and the
Live tab's column widths. Changing it resets those for installed apps.

zootr's own files don't depend on it. Config, seed history, labels and
session logs live in a `zootr` folder in the user's config folder, and
extracted dumps in a `zootr` folder in the cache folder:

| Platform | Config | Cache |
|---|---|---|
| macOS | `~/Library/Application Support/zootr` | `~/Library/Caches/zootr` |
| Windows | `%APPDATA%\zootr` | `%LOCALAPPDATA%\zootr` |
| Linux | `$XDG_CONFIG_HOME/zootr`, or `~/.config/zootr` | `$XDG_CACHE_HOME/zootr`, or `~/.cache/zootr` |

`ZOOTR_CONFIG` overrides the path of `config.json`, and the other files sit
beside it. `ZOOTR_CACHE` overrides the cache folder.

## Signing

### Updater key

The updater trusts only bundles signed with the key whose public half is
`plugins.updater.pubkey` in `app/src-tauri/tauri.conf.json`. Tagged builds
sign with two secrets:

| Secret | What it is |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | The private key from `pnpm tauri signer generate` |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | Its password |

- The maintainer keeps a copy of both in a password manager. A lost key means
  installed copies can't update again until players reinstall by hand.
- A new key pair means a new `pubkey`, and copies built with the old one
  can't install a release signed with the new one.
- Untagged builds have no key and pass `--config
  src-tauri/no-updater.conf.json` to turn the updater files off. Do the same
  for a local bundle: `pnpm tauri build --config src-tauri/no-updater.conf.json`.
- A debug build reads `ZOOTR_UPDATER_ENDPOINT` and `ZOOTR_UPDATER_PUBKEY` in
  place of the configured feed and key, to try an install against a local
  `latest.json`. A release build ignores both.

### Platform signing

There are no platform signing secrets yet. Without them:

- The macOS app keeps the ad-hoc signature `tauri.conf.json` asks for
  (`signingIdentity: "-"`) and isn't notarized. Players have to approve it in
  System Settings, Privacy and Security, the first time it opens.
- Windows shows a SmartScreen warning for the installers.
- Linux bundles aren't signed.

### macOS secrets

All optional. Add them under Settings, Secrets and variables, Actions. The
workflow passes on only the ones that are set.

| Secret | What it is |
|---|---|
| `APPLE_CERTIFICATE` | A Developer ID Application certificate with its private key, exported from Keychain Access as `.p12`, then base64 encoded (`base64 -i cert.p12`) |
| `APPLE_CERTIFICATE_PASSWORD` | The password chosen when exporting the `.p12` |
| `APPLE_SIGNING_IDENTITY` | The certificate's name in the keychain, `Developer ID Application: <name> (<team id>)`. It replaces the ad-hoc `-` from `tauri.conf.json` |
| `APPLE_ID` | The Apple Account that notarizes the app |
| `APPLE_PASSWORD` | An app-specific password for that account, made at account.apple.com. Not the account password |
| `APPLE_TEAM_ID` | The 10 character team ID from the Apple Developer account |

- Signing needs the first three.
- Notarizing needs all six. Tauri notarizes when `APPLE_ID`, `APPLE_PASSWORD`
  and `APPLE_TEAM_ID` are set.
- The app is signed with the debugger entitlement from
  `crates/zootr-cli/live.entitlements`, which the live features need. Check that
  notarization accepts it before relying on it.
- The CLI keeps its ad-hoc signature either way.

Windows and Linux have no secret slots yet. Tauri's guides cover adding
Windows code signing when it's wanted.

## The build cache

A tag can only restore caches saved on its own ref or on `main`. The
nightly builds on `main` each night that has a new merge, and saves the
cache the next tag starts from. Tag runs don't save one. The Release
workflow also runs by hand on `main`, from the Actions tab: it builds
everything, releases nothing and saves the cache too. Unused caches go
after 7 days, so a week with no merge makes the next release build cold,
once.
