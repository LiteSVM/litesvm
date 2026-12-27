# Contributing

## Pull request titles

PRs are squash-merged, and [release-please](https://github.com/googleapis/release-please) reads the resulting commit to choose the next version and write the changelogs. Titles must follow [Conventional Commits](https://www.conventionalcommits.org), and PRs shouldn't edit either `CHANGELOG.md`.

| Title | Rust crates (0.x) | Node package |
| --- | --- | --- |
| `fix:`, `perf:`, `revert:` | patch | patch |
| `feat:` | minor | minor |
| Any type with `!`, such as `feat!:` or `refactor!:` | minor | major |
| `chore:`, `docs:`, `refactor:`, `test:`, `build:`, `ci:` | no release | no release |

Choose the type by its effect on users. A dependency update that users should receive, such as a new Agave version, needs `fix:` or `feat:`; with `chore:` it isn't released.

The squash commit body counts too: a `BREAKING CHANGE:` footer there makes a breaking release, whatever the title says.

## Which packages are released

- **Rust crates** are released together, for any change outside `crates/node-litesvm`.
- **The Node package** is released for changes to `crates/node-litesvm`, `crates/litesvm` or `crates/persistence`, except their tests, test programs, benches and the `docs/` directory.

### Releasing Node after a root-only dependency change

The npm binary includes the workspace's Rust dependencies, but a PR that only changes the root `Cargo.toml` or `Cargo.lock` doesn't release Node. To release it, also change a file in `crates/node-litesvm` that isn't a test or in `docs/`, such as its `README.md`, in the same PR or a later one titled `fix:` or `feat:`.

## Releasing

1. After a push to `master`, release-please opens or updates the release PR if there is something new to release. If its CI runs are waiting for approval, approve them from the PR.
2. For a new Rust minor version, first merge a `docs:` PR that updates the `litesvm` 0.x versions in `README.md`. Don't push the edit to the release PR: release-please can overwrite its branch.
3. Merge the release PR. The Release workflow creates the tags and GitHub releases, then publishes to crates.io and npm.

### Recovering a failed release

- **A publish or build job failed:** use "Re-run failed jobs", or run the **Release** workflow from `master` with the tag (for example `v0.18.6` or `node-v1.6.6`) as its input. It publishes from the tagged commit and skips versions that are already published.
- **"Tag releases" failed:** re-run it to create any missing tags. If the re-run fails with `already_exists`, all the tags exist. Even if the re-run passes, it only publishes the tags it created, so then run the workflow with each tag that isn't on crates.io or npm yet.

For a run started by a push, "Re-run all jobs" doesn't publish tags that already exist. The workflow can't publish tags older than itself (`v0.18.5`, `node-v1.6.5` and earlier).

npm refuses to publish a stable version older than the current `latest`, so recover a failed Node release before shipping the next one.
