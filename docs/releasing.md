# Releasing fdash

Moving `main` to a commit of `dev` with a new version **is** the release (owner decision 2026-12-29): no tag by hand, no draft and
no click at the end. A fault is to be found before, by trying it locally or by the tests.

```sh
git push origin <commit of dev>:main   # only with the owner's yes, and only forward
```

Before a larger release start CI by hand on that commit, which builds and checks everything from nothing: `gh workflow run ci.yml --ref dev`. Also run
`pnpm check:module-removal --all`, which takes about an hour and is not part of CI.

## Release lines

| Line    | What it ships                                            | Tags                 | Version set in                           |
| ------- | -------------------------------------------------------- | -------------------- | ---------------------------------------- |
| Server  | The core with the web UI: one Docker image, no web image | `v<version>`         | `version` in the root `package.json`     |
| Desktop | The Electron app, naming the core version it embeds      | `desktop-v<version>` | `version` in `apps/desktop/package.json` |

Compatibility between the core and any client is the API version (`API_VERSION`, ADR-0015), not the release version. Until 1.0, stored
formats may still change without migrations (AGENTS.md).

Both lines ship the release build of the core in `rust/`. The plugin host and the desktop app's main process are the `tsc` output bundled into one file per
process (docs/architecture.md "Runtime bundles"), not minified; the web bundle is minified by Vite; nothing is obfuscated.

## What a push does

**A push to `dev`** runs CI. Beside its verdict, which waits for none of it, the run packages the commit twice from the same compiled files:

| Made             | Image                                                                          | Desktop app                                              |
| ---------------- | ------------------------------------------------------------------------------ | -------------------------------------------------------- |
| a beta           | on GHCR as `0.15.0-beta.3` and `dev`, once CI passed                           | "fdash beta", an artifact of the run                     |
| the next release | kept as an artifact, `unreleased-image-0.15.0-<platform>`, and nowhere visible | kept as an artifact, `unreleased-desktop-0.6.0-<system>` |

GitHub keeps artifacts for 90 days. There is no beta when nothing that ships changed since the last one (`tooling/ci/src/ships.ts`), nor when a newer commit came
before the files were compiled. A beta has no tag in git and no release on GitHub. One that fails shows as a failed job of the run, while the job `CI` stays green.

**A push to `main`** (`release.yml`) builds and checks nothing. For each line whose version has no tag yet it takes the packages of the run of `dev` for exactly
this commit and publishes them; it waits while that run goes on and refuses when there is none, it failed, or its files are gone. Without a new version it does nothing.

## Version numbers

**The version on `dev` is always that of the coming release.** It is the last released version raised once, by the highest level that any change since that release
needs, and never counted from the version that `dev` has now: two features after 0.14.1 give 0.15.0. Each line counts for itself; the desktop app has fdash
inside, so what raises fdash raises it by the same level.

| The change                            | Raises, while the major is 0 | From 1.0 on |
| ------------------------------------- | ---------------------------- | ----------- |
| a fix, or nothing that a user notices | the patch                    | the patch   |
| a feature                             | the minor                    | the minor   |
| a breaking change                     | the minor                    | the major   |

The change that needs it raises the version in its own commit, with one command:

```sh
pnpm release:raise
```

It reads the level from the groups of the changelog, so write the line first. Usually the first change after a release calls it: it opens the section of the next version in
the changelog, writes the version into the README and the deployment example, gives that of the released one its date (that of the tag) and marks the versions of the APIs that came out (docs/testing.md "Fingerprints of the
APIs"). When a later change needs a higher level, it raises the version and the section takes the new number. It may run at any time and changes nothing when all is right.

`pnpm release:check`, the first step of CI, fails and names the command when something that ships changed but the version is a released one, when it is lower or
higher than the rule says, when a released section got a new line, or when the changelog and `package.json` name different versions.

**1.0 comes only when the owner says so.** The command never makes it, and the check refuses 1.0.0 and above until `HIGHEST_MAJOR_VERSION` in
`tooling/release/src/release-tag.ts` is raised on purpose, with a line in `docs/decisions-log.md` that names the owner's decision. From 1.0 on stored data is
migrated (AGENTS.md).

**The number of a beta** counts the commits from the one that set the version, which is 1, and starts again with each version. It follows from the history alone, a merge
counting as one commit, so a commit always has the same number. Everywhere `0.14.1 < 0.15.0-beta.5 < 0.15.0-beta.12 < 0.15.0`.

The server reports the version in `/api/v1/health` and in its headers, and the web bundle carries it as its build id; About shows it with the commit. Other
builds keep ids of their own (CI the commit, the preview `git describe`, a plain `docker build` `dev`).

The versions of the plugin API and of the HTTP API are separate from these and follow their own rules (ADR-0048), and so are
those of the [SDKs](#sdks).

## Changelog

`CHANGELOG.md` is that of the server line, `apps/desktop/CHANGELOG.md` that of the desktop line. They are written by hand for the people who run and use fdash, in the
style of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the release notes are the section of the version.

- The first section is that of the coming version and has no date yet. A change that users notice adds its line there in the same commit: to the server's file when it is in the
  core, the web app or a built-in plugin (the desktop app has them inside), to the desktop's when only that app has it.
- A line says what is different for the user, in one sentence, without names of code, commits or internal history.
- The groups are "Breaking changes", "Added", "Changed", "Fixed" and "Removed", in this order. A breaking change says
  what the user has to do. A group without lines is left out.
- Links are full addresses, since the text also stands on the release page.
- What only plugin authors notice goes to the changelog of the SDK it concerns, or to both ([SDKs](#sdks)). What a user
  notices too has a line in each.
- A released section never changes. The date is missing in the file of the released commit itself, because no commit is made for a release.
- A section may be empty when users notice nothing; the release notes say so, and those of the desktop app always name the core inside.

## SDKs

| SDK                     | Version in                                                        | Changelog                                |
| ----------------------- | ----------------------------------------------------------------- | ---------------------------------------- |
| `@fdash-app/plugin-sdk` | `packages/plugin-sdk/package.json`, the same in `contracts` there | `packages/plugin-sdk/CHANGELOG.md`       |
| `fdash-plugin-sdk`      | `packages/fdash-plugin-sdk/Cargo.toml`                            | `packages/fdash-plugin-sdk/CHANGELOG.md` |

Owner decision of 2026-12-28: each SDK has a changelog of its own, for plugin authors, in the form above.

- **The version of an SDK is its own**, apart from that of the plugin API, of fdash and of the other SDK (ADR-0020). It changes only
  when a version of the SDK is prepared.
- **Each section begins with "Made for plugin API x.y.z."** Under "Unreleased" it is the current one, so a change that raises
  the version of the API changes that line too.
- **A breaking change raises the middle number**, also one of the SDK alone; all else raises the last. "Breaking changes" and "Removed" are
  what breaks the build of a plugin. 1.0 comes only when the owner says so, as above.
- Changes of `@fdash-app/contracts` that a plugin author notices stand in the changelog of the TypeScript SDK, with which it is
  published at the same version (ADR-0035).
- What fdash does with plugins (the manifest, the host, the harness) belongs to the SDKs whose plugins it concerns; what concerns
  pages, only to that of TypeScript.

`pnpm release:prepare-sdk plugin-sdk 0.7.0` (or `fdash-plugin-sdk`) turns "Unreleased" into the section of the version and sets
the version where it stands. It refuses what breaks these rules, which `tooling/release/src/sdk-release.test.ts` checks too. It
makes no tag and publishes nothing, and no workflow does.

Neither SDK is published yet. The npm package carries its changelog through `files`; cargo packs every file of the crate's
folder. Before the crate can be published, `src/bindings.rs` has to find the interface inside the package: it reads
`../contracts/wit` now.

## Images

| Tag              | Registries                                                | Moves                                             |
| ---------------- | --------------------------------------------------------- | ------------------------------------------------- |
| `0.15.0`         | Docker Hub `damson/fdash`, GHCR `ghcr.io/fdash-app/fdash` | never                                             |
| `0.15`, `latest` | both                                                      | to the newest release                             |
| `0.15.0-beta.3`  | GHCR                                                      | never                                             |
| `dev`            | GHCR                                                      | to the newest beta, or to a release newer than it |

Each is for `linux/amd64` and `linux/arm64`, with SBOM and provenance attestations, and is what `docker build .` makes. The Node in it, that of the base image,
runs plugins in JavaScript and the health check.

**The published image is the checked one.** Each platform is built on a runner of its kind, nothing under emulation, into an archive (`.github/actions/build-image`).
`tooling/docker/check-image.sh` checks the image taken from that archive, and `tooling/docker/publish-image.sh` sends the archive byte for byte to the registries by
its digest and joins both platforms under the tag last. So a tag that is there is whole. A tag of the same commit stays as it is when a run is repeated, and one of
another commit is an error. `tooling/docker/move-dev-tag.sh` never moves `dev` back to an older commit.

An upload that fails before its tag leaves an image without one on GHCR. Nothing deletes these: every multi-platform tag is made of images that GHCR lists as "untagged",
so a clean-up that takes the wrong one breaks a release.

The size budgets stand in `check-image.sh`, one per platform, for the unpacked size (the bytes of `docker export`). Docker's
own figure is the compressed size on some versions. When a new base image exceeds one, set it anew from the
size that the check prints for both platforms.

## When a release fails

**"Re-run failed jobs"** in the run of **Release** goes on after any failure: each step first looks what an earlier try did. Do it before `main` moves again. The two lines are
independent, so one may be out while the other waits.

| It fails                                  | What others see until it is repeated                            | What to do                                                                                |
| ----------------------------------------- | --------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| the check of the version                  | nothing                                                         | `dev` was red for the same reason: mend it there                                          |
| no run of `dev` for the commit            | nothing                                                         | push the commit to `dev` first                                                            |
| CI on `dev` or its packages failed        | nothing                                                         | re-run the failed jobs of that run, then those of **Release**; or mend it on `dev`        |
| the files are older than 90 days          | nothing                                                         | push any commit to `dev` and move `main` to it (GitHub repeats a run only within 30 days) |
| sending the image                         | nothing: images without a tag                                   | re-run                                                                                    |
| between the registries                    | `0.15.0` on GHCR alone, which no document names yet             | re-run                                                                                    |
| the release on GitHub                     | the image under its version; `latest` is still the last release | re-run; it makes tag and release together, or finishes with the tag that is there         |
| uploading the packages of the desktop app | nothing: the release is a draft until all are there             | re-run, then delete the draft that is left                                                |
| `latest`, `0.15`, `dev` or the overview   | the release, while `latest` is still the last one               | re-run                                                                                    |

A tag or a release is never moved or replaced. What is out and wrong is mended by the next version.

When `dev` was already ahead of the released commit, its next push fails until somebody runs `pnpm release:raise`, which moves the lines that did not come out into the next
section. The betas made in between keep the number of the released version.

## One-time setup (owner)

1. Repository secrets (Settings, Secrets and variables, Actions): `DOCKERHUB_USERNAME` and
   `DOCKERHUB_TOKEN`, a Docker Hub personal access token with **Read, Write, Delete** scope (the
   overview update needs more than Read and Write). Only the job that publishes a release reads them.
2. GHCR needs no secret (the workflow's `GITHUB_TOKEN` with `packages: write`).
3. Recommended: a ruleset that lets nobody move or delete the tags `v*` and `desktop-v*`, and one that allows only the owner to push `main`, without force.

## Files of a release

What is compiled for a release is made by the first stages of the Dockerfile, once in a run for all that takes it:

| Stage            | Files                                                                                                                        |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `release-core`   | the core's executable for the platform of the machine                                                                        |
| `release-shared` | what is the same on every platform: the plugins in Rust, the text logic of the web app, all licence texts of what is in Rust |

They lie in a tar at the places of the repository where the scripts look for them with `FDASH_BUILT=1`, so unpacking it is all it takes
(`.github/actions/build-release-files` makes them, `.github/actions/release-files` takes them, from the same run only). The core for Windows is built
on Windows (`pnpm build:rust`), with the clipboard helper of the desktop app beside it (`fdash-clipboard.exe`).

The startup measurement, the image and the desktop packages of a run take the same files, for the coming release and for the beta. So the
provenance of an image names its run and commit, and the steps that compiled its files stand in the log of that run.

One executable serves the image and the desktop app on every supported Linux. It is linked on Debian 13 (glibc 2.41), but what it takes from glibc
is all in 2.34; built on Debian 12 and on Ubuntu 24.04 it asks for the same. The staging refuses one that asks for more
(`tooling/release/src/glibc.ts`). Should that happen, build the stage `rust-build` on an older Debian. On 2026-12-29 the file ran on Ubuntu 22.04, Debian 12 and AlmaLinux 9
with every symbol resolved at the start. musl is no way out: it has neither `close_range` nor
`posix_spawn_file_actions_addclosefrom_np`, with which the core keeps open files from its workers and plugins.

To make the image from files that are there already:

```sh
docker build --target release-files --output type=local,dest=.test-tmp/release .
docker build --build-context release-files=.test-tmp/release -t fdash:local .
```

### Trying it before the image by hand

`docker build -t fdash:local .` builds the image for this machine, `tooling/docker/check-image.sh fdash:local` checks it.
The arm64 image on an amd64 machine, slow because everything runs under emulation:

```sh
docker run --privileged --rm tonistiigi/binfmt --install arm64   # until the next restart
docker build --platform linux/arm64 -t fdash:arm64 .
tooling/docker/check-image.sh fdash:arm64
```

`pnpm build:rust` builds the same executable for this machine, on Windows with the C runtime linked in,
into `rust/target/ship/release`. The licence texts of its crates come from `cargo-about` 0.9.3 with
`rust/about.toml`; the image build and the packaging of the desktop app run it. They also build the plugins in Rust
and put the licence texts of their crates into `plugins/<id>/dist/licenses/rust-crates.md`
(`tooling/rust/release-licences.mjs` with `plugins/about.toml`, `tooling/rust-plugins/licence-texts.mjs`).

## Verifying the published image

```sh
docker pull damson/fdash:0.9.0
tooling/docker/check-image.sh damson/fdash:0.9.0
docker run --rm --entrypoint node damson/fdash:0.9.0 -e "console.log(process.env.FDASH_VERSION)"   # 0.9.0
docker buildx imagetools inspect ghcr.io/fdash-app/fdash:0.9.0   # lists linux/amd64 and linux/arm64
```

`check-image.sh` takes an optional second argument, a file to append a Markdown summary to. It checks
the image of the platform that Docker pulled; with emulation set up, also one of another platform.

## Desktop line

The desktop app (`apps/desktop`, ADR-0006) embeds the core of the root `package.json`. Its release is marked as a preview on GitHub. A release has the packages of
both systems or does not appear.

CI packages it on two runners, unsigned: Linux (AppImage and deb) and Windows (NSIS). Each runs `tooling/desktop/package-desktop.mjs`: it builds the web app, stages the core
and the bundled runtime (`tooling/desktop/stage-desktop.mjs`) and runs electron-builder (`apps/desktop/electron-builder.config.cjs`). Then it tests the unpacked app: plugins
cannot leave their sandbox on the Node it brings, and the desktop end-to-end tests pass.

**The beta is an app of its own**, "fdash beta", with another id, executable, package and data folder (`fdash-beta`), so it runs beside the released app and
never touches its data. `tooling/release/src/app-identity.ts` decides that. Install it from the artifacts of the newest run of CI on `dev`.

Files are named `fdash-desktop-<desktop>-core-<core>-<os>-<arch>.<ext>`, for example
`fdash-desktop-0.1.0-core-0.9.0-linux-x64.AppImage` (`<arch>` in Node's names: `x64`, `arm64`); those of the beta begin with `fdash-beta`.

To build locally, after `pnpm install` and with the Rust toolchain and its target `wasm32-unknown-unknown` (`cargo-about` is built into `.test-tmp/cargo-about` the
first time):

```sh
pnpm --filter @fdash-app/desktop package:local --linux AppImage deb
```

It runs `tooling/desktop/package-desktop.mjs`, the same script as CI: `pnpm build` with
`VITE_FDASH_BUILD` set to the root version (otherwise the app suggests a reload on every start, and
the staging's `check-stage` refuses the tree), the release build of the core, the staging, electron-builder, and the
size budgets below. `--beta` makes the app of the beta. On Windows, `--win dir` makes
only the unpacked app (`win-unpacked/fdash.exe`), no installer. Output in
`apps/desktop/release/`; `FDASH_DESKTOP_EXECUTABLE=apps/desktop/release/linux-unpacked/fdash-desktop
xvfb-run -a pnpm test:e2e:desktop` tests the packaged app.

### Source map of the web app

The desktop packages leave out the source map of the web build (`apps/web/dist/assets/*.js.map`, 5.4 MB); the Docker
images keep it. To read a stack trace of a released app, build the map again from its tag: check out
`desktop-v<version>`, `pnpm install --frozen-lockfile`, then `VITE_FDASH_BUILD=<root version> pnpm build`. It belongs to the
release when the script beside it has the same name (`index-<hash>.js`) as in the app's `resources/core/apps/web/dist/assets`.

The Linux files need glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9): the core asks for it ([Files of a release](#files-of-a-release)), and Electron
itself needs 2.25. The packages are made on `ubuntu-24.04`, not `ubuntu-latest`, so the tools change only on purpose.

### Sizes

Measured on 2026-12-24, in MB of 1,000,000 bytes. "Before" is the last build with the former Node core.

| What                       | Before       | Now   | Budget | Where the budget is                   |
| -------------------------- | ------------ | ----- | ------ | ------------------------------------- |
| AppImage                   | 141.4        | 199.4 | 220    | `tooling/desktop/package-desktop.mjs` |
| deb                        | 112.7        | 154.7 | 172    | the same                              |
| Windows installer          | 134.0        | 166.2 | 183    | the same                              |
| Windows as a 7z archive    | 110.7        | 139.1 | 153    | the same                              |
| App unpacked, Linux        | 321.4        | 491.1 |        |                                       |
| App unpacked, Windows      | 410.1        | 527.9 |        |                                       |
| `resources/core`, Linux    | 23.2         | 38.9  | 62     | `tooling/release/src/staged-shape.ts` |
| `resources/core`, Windows  | 23.2         | 40.3  | 62     | the same                              |
| `/app` of the image, amd64 | 30.3         | 44.2  | 62     | the same                              |
| Image unpacked, amd64      | 287.1        | 301.0 | 320    | `tooling/docker/check-image.sh`       |
| Image unpacked, arm64      | not measured | 321   | 340    | the same                              |

The Node for plugins in JavaScript makes most of the difference (ADR-0041): 153.9 MB unpacked on Linux and 100.7 MB on Windows. The
installer is that of the runs 51632910940 and 51640048615 on GitHub. A 7z archive is not released; it is
what a machine can measure on which no part of an installer may run, as electron-builder does to make the uninstaller.

### When the core gets larger

The core's executable has a limit of its own (`MAX_EXECUTABLE_BYTES` in `staged-shape.ts`, 37.5 MB). It is an alarm, not a wall (owner decision
2026-12-26, ADR-0056):

1. Who hits it finds out what grew, by crate: `pnpm size:core` on Windows, in the tree of the last release and in the new one, there with
   `--compare <core-size.json of the first>`.
2. fdash's own code of an approved feature may raise it, in the same change, with a line in the decisions log that names feature and size.
   The new limit is the measured size plus 5 percent, rounded up to half a megabyte.
3. A third-party crate that adds more than 0.5 MB needs its alternatives measured and the owner's yes, whether or not the limit is
   reached. The same holds for an update of one.
4. It is never raised for symbols left in, a second version of a crate, an unused Cargo feature of a dependency, or a size nobody can explain.
5. After a release it may also go down by the same formula.

The clipboard helper of the Windows desktop app (`fdash-clipboard.exe`, ADR-0063) has a limit by the same rules
(`MAX_HELPER_BYTES`, 2.0 MB). On 2026-12-31 it had 1.61 MB, as the release build made it on a Windows 11 machine (1.36 MB before it
offered files that are only fetched when they are pasted); it is a file of `resources/core`, and nothing of it is in `fdash-server.exe`.

### Node of the desktop app

The package brings the official Node for JavaScript plugins (ADR-0041), staged by
`tooling/desktop/stage-node.mjs`. Its version is the one in `.node-version`. To change it:

1. Write the version into `.node-version`. CI and the desktop app follow it; `pnpm check` fails until step 2 is done.
2. Take `SHASUMS256.txt` and `SHASUMS256.txt.sig` from `https://nodejs.org/dist/v<version>/`, check the signature
   (`gpg --verify`, keys from https://github.com/nodejs/release-keys) and copy the lines of `linux-x64.tar.gz` and
   `win-x64.zip` into `tooling/desktop/node-files.sha256`.
3. Run `pnpm test:conformance --node <the new executable> intruder` on both systems.

The Linux package also brings Debian's `libatomic.so.1`, pinned in `stage-node.mjs`; staging it needs `dpkg-deb`.

### Runners and signing

desktop-v0.1.0 is built on Electron 46.0.0-beta.7 and published as a **pre-release** (owner
decision 2026-12-23); its changelog says so. Move to a stable 46.x when it exists.

**Unsigned files.** Windows SmartScreen warns about the unsigned installer (More info, Run anyway).

**macOS.** The first release has no macOS package (owner, 2026-12-24), so the workflow does not build one; the `mac`
settings of `electron-builder.config.cjs` stay. A dmg needs a core that runs
on macOS, which it does not yet. After that, to bring it back:

- in `release.yml`, a matrix entry of `desktop-files` and one of `desktop-build` with `runner: macos-latest`, and `*.dmg` in the check of `desktop-draft`;
- in `.github/actions/package-desktop`, its targets (`--mac dmg`) and `fdash-desktop-*.dmg` among the uploaded files; in
  `build-release-files`, the name of its executable;
- in the README, the download and how to open an app that is not notarised (below).

In two trial runs (the first was 51370655728) no macOS runner picked the job up and it ended as cancelled without a step, which
marks the whole run as failed. `timeout-minutes` counts only from the job's start, not its time in the queue. `macos-latest`
builds for `arm64`. The dmg is signed ad hoc (`identity: "-"` in the electron-builder
config, no hardened runtime, no notarisation): without any signature, Apple Silicon reports a
downloaded app as "damaged" with no way past it; with the ad-hoc signature Gatekeeper only warns.
Users open it the first time with a right click on the app, Open (on macOS 15 and later: open it
once, then System Settings, Privacy & Security, Open Anyway), or remove the quarantine flag:
`xattr -dr com.apple.quarantine /Applications/fdash.app`. This could not be verified on the Linux
build machine; check it on a Mac before publishing the draft.

Not covered yet: signing with a developer identity and notarisation, the other Electron fuses (M6-28),
auto-update, and builds for a second architecture per OS.

## Before the first release (owner)

1. **Repository in the organisation `fdash-app`**: transferred on 2026-12-24 (decisions-log), and
   every address in the repository names `fdash-app/fdash`; the Docker Hub image `damson/fdash`
   stays. GitHub redirects the old URLs. `tooling/architecture/src/repository-address.test.ts`
   fails when a living file names the old address (history is its only exception).
   Still to do:
   - Check that the secrets `DOCKERHUB_USERNAME` and `DOCKERHUB_TOKEN` exist in the moved
     repository (the CLA workflow needs none but `GITHUB_TOKEN`).
   - The GHCR package is created under the organisation by the first publish; make it public there
     ("One-time setup").
   - In every other clone, point `origin` at the new address. The history of `dev` was squashed on
     2026-12-23, so check out `origin/dev` afresh instead of pulling (commit or copy away local
     work first; the last command resets the local `dev`):

     ```sh
     git remote set-url origin https://github.com/fdash-app/fdash.git
     git fetch origin
     git checkout -B dev origin/dev
     ```

   The desktop app id is `io.github.fdash-app.fdash` (owner, 2026-12-24;
   `apps/desktop/electron-builder.config.cjs`). Keep it from the first release on: another id is a
   new app for the operating system (the bundle id on macOS; on Windows the AppUserModelID and the
   installer's registration, so pins and notification settings start afresh and an update no longer
   replaces the installed app). The data folder does not depend on it (`<appData>/fdash`,
   docs/architecture/desktop.md "Data").
   A test build installed on Windows with the earlier id `io.github.damesene.fdash` is not replaced
   by a build with the new one, although both install into the same folder by default: uninstall it
   first (Settings, Apps). The uninstaller keeps the data folder, so settings and jobs stay.
2. **Publish the npm packages** `@fdash-app/contracts` and then `@fdash-app/plugin-sdk`
   from a clean checkout (`pnpm publish` in each package, ADR-0035). The release
   workflow does not publish to npm.
