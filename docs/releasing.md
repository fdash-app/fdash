# Releasing fdash

How the owner releases fdash. The rules come from the owner's decisions of 2026-12-21
(`docs/decisions-log.md`, brief section 13 "Releases and versions"); the automation is
`.github/workflows/release.yml` and `tooling/release/`.

## Release lines

| Line    | What it ships                                            | Tags                 | Version set in                           |
| ------- | -------------------------------------------------------- | -------------------- | ---------------------------------------- |
| Server  | The core with the web UI: one Docker image, no web image | `v<version>`         | `version` in the root `package.json`     |
| Desktop | The Electron app, naming the core version it embeds      | `desktop-v<version>` | `version` in `apps/desktop/package.json` |

The first releases are `v0.9.0` and `desktop-v0.1.0`; the next versions follow [Version numbers](#version-numbers). Until 1.0, stored formats may still change
without migrations (AGENTS.md). Compatibility between the core and any client is the API version
(`API_VERSION` in `packages/contracts/src/versioning.ts`, ADR-0015), not the release version.

The release version is set in one place, the root `package.json` (`pnpm release:prepare` does it). The workflow refuses a tag that
does not name it (`pnpm release:check-tag v<version>` runs the same check locally) and builds the
image with `FDASH_VERSION=<version>`, which the server reports in `/api/v1/health` and in its
headers and the web bundle carries as its build id; About shows it as the core version. Builds
outside a release keep their own ids (CI the commit SHA, the preview `git describe`, a plain
`docker build` `dev`).

Both lines ship the release build of the core in `rust/`. The plugin host and the desktop app's main process are the `tsc` output bundled into one file per
process (docs/architecture.md "Runtime bundles"), not minified; the web bundle is minified by
Vite; nothing is obfuscated.

## Branches

Development happens on `dev`. A release goes through `main`: when `dev` is ready and its CI is green, `main` moves forward to
that commit, and the tags are pushed with it. Nothing is committed to `main` directly, so it never holds anything that `dev`
does not, and it always shows the README and the changelog of the last release.

```sh
git push origin <commit of dev>:main   # refused unless main only moves forward
```

## Version numbers

Owner decision of 2026-12-25, for both lines from their first release on:

| The release has                           | Raise     | Example             |
| ----------------------------------------- | --------- | ------------------- |
| only fixes                                | the patch | `0.9.0` to `0.9.1`  |
| anything else: features, breaking changes | the minor | `0.9.1` to `0.10.0` |

`release:prepare` and `release:check-tag` refuse a patch version whose changelog section has another group than "Fixed".

**1.0 comes only when the owner says so.** Both commands refuse 1.0.0 and above, release candidates included, until
`HIGHEST_MAJOR_VERSION` in `tooling/release/src/release-tag.ts` is raised on purpose, with a line in
`docs/decisions-log.md` that names the owner's decision. From 1.0 on stored data is migrated (AGENTS.md).

The versions of the plugin API and of the HTTP API are separate from these and follow their own rules (ADR-0048), and so are
those of the [SDKs](#sdks).

## Changelog

`CHANGELOG.md` is that of the server line, `apps/desktop/CHANGELOG.md` that of the desktop line, which has a version and
users of its own. They are written by hand for the people who run and use fdash, in the style of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the release notes are the section of the version.

- A change that users notice adds its line under "Unreleased" in the same change: to the server's file when it is in the
  core, the web app or a built-in plugin (the desktop app has them inside), to the desktop's when only that app has it.
- A line says what is different for the user, in one sentence, without names of code, commits or internal history.
- The groups are "Breaking changes", "Added", "Changed", "Fixed" and "Removed", in this order. A breaking change says
  what the user has to do. A group without lines is left out.
- Links are full addresses, since the text also stands on the release page.
- What only plugin authors notice goes to the changelog of the SDK it concerns, or to both ([SDKs](#sdks)). What a user
  notices too has a line in each.
- A released section never changes.
- When a desktop release only brings a newer core, its section says so and links to the server's changelog.

`tooling/release/src/changelog.test.ts` checks the form of both files, and that the version of each line has a section.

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

Published only when the owner publishes a release, never when the draft is created:

- Docker Hub `damson/fdash`
- GHCR `ghcr.io/fdash-app/fdash`

Each for `linux/amd64` and `linux/arm64`, with SBOM and provenance attestations. It is what
`docker build .` makes. The Node in it, that of the base image, runs plugins in JavaScript and the health check.

**The published image is the checked one.** For a tag, `.github/workflows/image.yml` builds each platform on a GitHub runner of that
kind (`ubuntu-24.04-arm` for arm64,
[free for public repositories](https://docs.github.com/en/actions/reference/runners/github-hosted-runners)), with the whole
Dockerfile and from nothing, so the provenance tells how everything in it was made. Nothing is compiled or checked under
emulation. It pushes the image to GHCR by its digest, without a tag, takes it back from there and runs
`tooling/docker/check-image.sh` on it. The digests of the two checked images go into the draft release as `image-digests.txt`.
Publishing builds nothing: `tooling/docker/publish-tags.sh` joins exactly these two, with their attestations, under the tags and copies them to
Docker Hub. It refuses an image whose labels name another version or commit.

What others can see before the release is published: the draft and its file, nobody without the right to push. The images without a tag,
whoever looks for them: GHCR lists them as "untagged" on the page of the package, the log of the run names their digests, and
with a digest anybody can pull one. Nothing calls them a release: they are under no tag, `latest` does not move, and Docker Hub does not have them.

They stay until somebody deletes them, so a draft may wait for weeks. What is published then is what was checked: Debian and Node in
it are of the day of the tag. For newer ones release a new version. The images of a draft that is thrown away stay in GHCR as untagged; delete them on the page of the package
when they bother, but never the untagged images of a published release, because its tags are made of them.

On `dev`, `ci/next` and pull requests the CI builds and checks both platforms when something changed that can break them (docs/testing.md "CI").

The size budgets stand in `check-image.sh`, one per platform, for the unpacked size (the bytes of `docker export`). Docker's
own figure is the compressed size on some versions. When a new base image exceeds one, set it anew from the
size that the check prints for both platforms.

Tags:

| Release                     | Image tags               |
| --------------------------- | ------------------------ |
| `v0.9.0` (final)            | `0.9.0`, `0.9`, `latest` |
| `v0.9.1-rc.1` (pre-release) | `0.9.1-rc.1` only        |

The Docker Hub overview is replaced by `README.md` (relative links pointing at GitHub) on every
publish.

## Files of a release

What is compiled for a release is made by the first stages of the Dockerfile, once in a run for all that takes it:

| Stage            | Files                                                                                                                        |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------- |
| `release-core`   | the core's executable for the platform of the machine                                                                        |
| `release-shared` | what is the same on every platform: the plugins in Rust, the text logic of the web app, all licence texts of what is in Rust |

They lie in a tar at the places of the repository where the scripts look for them with `FDASH_BUILT=1`, so unpacking it is all it takes
(`.github/actions/build-release-files` makes them, `.github/actions/release-files` takes them, from the same run only). The core for Windows is built
on Windows (`pnpm build:rust`).

- **CI**: the startup measurement, the image and the desktop packages take the same files.
- **A desktop tag**: both packages take the same files.
- **A server tag**: each platform is one build of the whole Dockerfile. Its core has no other user, and handed over files would leave a gap in the provenance.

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

## One-time setup (owner)

1. Repository secrets (Settings, Secrets and variables, Actions): `DOCKERHUB_USERNAME` and
   `DOCKERHUB_TOKEN`, a Docker Hub personal access token with **Read, Write, Delete** scope (the
   overview update needs more than Read and Write).
2. The Docker Hub repository `damson/fdash` exists (public).
3. GHCR needs no secret (the workflow's `GITHUB_TOKEN` with `packages: write`). After the first
   publish, the package `fdash` is private: make it public in the package settings and check that
   it is linked to the repository.

## Releasing a server version

1. Finish the steps 2 to 4 on `dev` and wait until the CI run of the commit is green. Also run
   `pnpm check:module-removal --all` there: it proves that every feature module can still be removed, takes about an hour and is not part of CI.
2. Update the README where it describes the state of the project (it becomes the Docker Hub
   overview).
3. Run `pnpm release:prepare v0.9.0`. It turns "Unreleased" of `CHANGELOG.md` into the section of the version with
   today's date (UTC) and sets `version` in the root `package.json`. For a version that has its section already and no tag it
   only renews the date. A pre-release such as `v0.10.0-rc.1` gets a section of its own; the final version then needs one
   too, for those who skipped the pre-release. Read the section once more.
   Then run `pnpm api:update --release v0.9.0` and commit both: `chore: release 0.9.0`. The second command marks the
   versions of the plugin API and the HTTP API as released, after which their fingerprints never change
   (docs/testing.md "Fingerprints of the APIs"), and keeps the WebAssembly test plugin beside that of the plugin API
   (`0.7.0.wasm`), and the sample screens (`0.7.0.js`): commit both too. The workflow refuses a tag without its section in the
   changelog or with lines left under "Unreleased", one without the mark, and one when a file that
   an earlier release marked is gone or marked anew. To take a mark back, see "Taking a mark back".
4. Preview the notes if you like: `pnpm release:notes v0.9.0`.
5. Tag the commit and push `main` ([Branches](#branches)) together with the tag, and with that of the desktop app when it is released too:

   ```sh
   git fetch origin
   git tag -a v0.9.0 -m "fdash 0.9.0" origin/dev
   git push --atomic origin origin/dev:main v0.9.0   # both or nothing
   ```

   The CI of `main`, where everything runs and is built from nothing, also what the run on `dev` left out (docs/testing.md "CI"), and the
   build of the tag run side by side. Nothing is published before that CI is green ([CI of main](#ci-of-main)).

6. The **Release** workflow builds the image for amd64 and arm64, pushes both to GHCR without a tag ([Images](#images)), runs `tooling/docker/check-image.sh` on both
   (size budget, licence texts, hardened start, jobs, a plugin, PUID/PGID, `--user`, clean stop; the image's
   staging already checked the build id and the licence texts with `release check-stage`) and then creates a **draft**
   release `fdash 0.9.0` (marked pre-release when the version has a `-`) with their digests. If the image check
   fails, no draft appears: fix, delete the tag (`git push origin :v0.9.0`, `git tag -d v0.9.0`)
   and tag again.
7. Review the draft on GitHub (Releases). Its notes are the section of the version in `CHANGELOG.md`,
   then the API version and the image names.
8. When the CI run of the commit on `main` is green, **publish** the release. That checks the tag against
   `package.json` again, asks for that CI run, publishes the images checked in step 6 in both registries with the
   tags above and syncs the Docker Hub overview, in about two minutes. Leave `image-digests.txt` in the release: publishing reads it, and
   everybody can compare what they pulled with it. Without it nothing is published.

### CI of main

The jobs `publish-image` and `desktop-draft` ask GitHub for the newest run of `ci.yml` that a push to `main` started for exactly the
tagged commit (`tooling/release/src/main-ci.ts`). Without one that passed they end before anything is published or drafted, and say
why. Runs of `dev`, of a pull request or started by hand do not count, and no answer of GitHub is a no.

| CI of `main`        | What to do                                                                                                   |
| ------------------- | ------------------------------------------------------------------------------------------------------------ |
| still runs          | wait until it is green, then "Re-run failed jobs" in the run of **Release**; nothing is built again          |
| cancelled, a hiccup | "Re-run failed jobs" in the CI run, then the same in the run of **Release**                                  |
| really failed       | do not publish: delete the tag (and the draft), fix on `dev`, and begin again with step 5 for the new commit |

The jobs refuse and do not wait: one that waits holds a runner that CI needs, and running it again takes a minute. GitHub shows
a published release at once, also when its image is refused, so look at the CI run before step 8.

Pushing `main` again before its run has ended cancels that run (`concurrency` in `ci.yml`).

### Taking a mark back

The mark is the promise of a **published** final release. While nothing is published it may go: a release that failed before
step 8, or a release candidate, which promises nothing. Only when the API has to change once more:

1. In the files of `packages/contracts/api/` that name this tag, write `"released": null` (or revert the commit when it
   did nothing else). A file that names an earlier release stays as it is.
2. Change the API, `pnpm api:update` (it also takes the kept component away), and mark again with `--release` and the tag of the next try.

After publishing a final release a mark never goes; the check of the next tag finds it out.

### Building the image by hand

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

The desktop app (`apps/desktop`, ADR-0006) has its own version, set in one place:
`version` in `apps/desktop/package.json`; it embeds the core of the root `package.json`.
`pnpm release:check-tag desktop-v<version>` checks a tag against it.

1. Run `pnpm release:prepare desktop-v0.1.0`: as for the server, with `apps/desktop/CHANGELOG.md` and
   `apps/desktop/package.json`. When a version of the plugin API or the HTTP API is in no release yet, the
   desktop release is the first with it: run `pnpm api:update --release desktop-v0.1.0`, which writes nothing otherwise.
   Commit, push, wait for CI.
2. Tag the commit and push `main` ([Branches](#branches)) together with the tag, as for the server:
   `git tag -a desktop-v0.1.0 -m "fdash desktop 0.1.0" origin/dev && git push --atomic origin origin/dev:main desktop-v0.1.0`.
   For a release of both lines, name both tags in one push.
3. The workflow checks the tag, makes the [files of a release](#files-of-a-release) from nothing (`desktop-files`) and packages the app with them
   on two runners (`desktop-build`), unsigned:
   Linux (AppImage and deb) and Windows (NSIS, **experimental**: for a tag `continue-on-error`,
   a failed Windows build is left out of the draft). Each installs the workspace and runs
   `tooling/desktop/package-desktop.mjs`: it builds the web app, stages the core and the bundled runtime
   (`tooling/desktop/stage-desktop.mjs`, as the Docker image does) and runs electron-builder (`apps/desktop/electron-builder.config.cjs`,
   app id `io.github.fdash-app.fdash`). Then it tests the unpacked app: plugins cannot leave their sandbox on the Node
   it brings, and the desktop end-to-end tests pass.
4. `desktop-draft` asks for the CI of `main` ([CI of main](#ci-of-main)), because nothing runs when the owner publishes. When it is still running,
   run the failed job again once it is green; the built files are kept for 7 days. Then it creates a **draft pre-release** "fdash desktop <version> (preview)" with the
   files and the notes: the section of its changelog and the embedded core version
   (`pnpm release:notes desktop-v<version>` previews them).
5. The owner downloads the files, tries them, reads the notes and publishes. Nothing else happens
   on publishing (no image, no auto-update feed).

Files are named `fdash-desktop-<desktop>-core-<core>-<os>-<arch>.<ext>`, for example
`fdash-desktop-0.1.0-core-0.9.0-linux-x64.AppImage` (`<arch>` in Node's names: `x64`, `arm64`;
each runner builds its own architecture).

On `dev`, `ci/next` and pull requests the CI job "Desktop packages" does the same on both systems when something changed that can break the packages
(docs/testing.md "CI"), and a failure on Windows fails it. The packages are artifacts of the run (`desktop-Linux`, `desktop-Windows`) for 7 days.

**A rehearsal without a tag:** start the workflow **Release** by hand (`gh workflow run release.yml --ref dev`). It builds and checks both images and both
packages from nothing, pushes nothing and drafts nothing.

To build locally, after `pnpm install` and with the Rust toolchain and its target `wasm32-unknown-unknown` (`cargo-about` is built into `.test-tmp/cargo-about` the
first time):

```sh
pnpm --filter @fdash-app/desktop package:local --linux AppImage deb
```

It runs `tooling/desktop/package-desktop.mjs`, the same script as the workflow: `pnpm build` with
`VITE_FDASH_BUILD` set to the root version (otherwise the app suggests a reload on every start, and
the staging's `check-stage` refuses the tree), the release build of the core, the staging, electron-builder, and the
size budgets below. On Windows, `--win dir` makes
only the unpacked app (`win-unpacked/fdash.exe`), no installer. Output in
`apps/desktop/release/`; `FDASH_DESKTOP_EXECUTABLE=apps/desktop/release/linux-unpacked/fdash-desktop
xvfb-run -a pnpm test:e2e:desktop` tests the packaged app.

### Source map of the web app

The desktop packages leave out the source map of the web build (`apps/web/dist/assets/*.js.map`, 5.4 MB); the Docker
images keep it. To read a stack trace of a released app, build the map again from its tag: check out
`desktop-v<version>`, `pnpm install --frozen-lockfile`, then `VITE_FDASH_BUILD=<root version> pnpm build`. It belongs to the
release when the script beside it has the same name (`index-<hash>.js`) as in the app's `resources/core/apps/web/dist/assets`.

The Linux files need glibc 2.34 or newer (Ubuntu 22.04, Debian 12, RHEL 9): the core asks for it ([Files of a release](#files-of-a-release)), and Electron
itself needs 2.25. The packages are made on `ubuntu-24.04`, not `ubuntu-latest`, in CI and for a tag, so both are made by the same tools.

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

The core's executable has a limit of its own (`MAX_EXECUTABLE_BYTES` in `staged-shape.ts`, 35.5 MB). It is an alarm, not a wall (owner decision
2026-12-26, ADR-0056):

1. Who hits it finds out what grew, by crate: `pnpm size:core` on Windows, in the tree of the last release and in the new one, there with
   `--compare <core-size.json of the first>`.
2. fdash's own code of an approved feature may raise it, in the same change, with a line in the decisions log that names feature and size.
   The new limit is the measured size plus 5 percent, rounded up to half a megabyte.
3. A third-party crate that adds more than 0.5 MB needs its alternatives measured and the owner's yes, whether or not the limit is
   reached. The same holds for an update of one.
4. It is never raised for symbols left in, a second version of a crate, an unused Cargo feature of a dependency, or a size nobody can explain.
5. After a release it may also go down by the same formula.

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
