# Contributing

## Pull request titles

PRs are squash-merged, and [release-please](https://github.com/googleapis/release-please) reads the resulting commit to choose the next version and write the changelogs. Titles must follow [Conventional Commits](https://www.conventionalcommits.org), and PRs shouldn't edit either `CHANGELOG.md`.

| Title | Rust crates (0.x) | Node package |
| --- | --- | --- |
| `fix:`, `perf:` | patch | patch |
| `feat:` | minor | minor |
| `feat!:`, `fix!:` | minor | major |
| `chore:`, `docs:`, `refactor:`, `test:`, `build:`, `ci:` | no release | no release |

Choose the type by its effect on users. A dependency update that users should receive, such as a new Agave version, needs `fix:` or `feat:`; with `chore:` it isn't released.

## Which packages are released

- **Rust crates** are released together, for any change outside `crates/node-litesvm`.
- **The Node package** is released for changes to `crates/node-litesvm`, `crates/litesvm` or `crates/persistence`, except their tests, benches and docs.

### Releasing Node after a root-only dependency change

The npm binary includes the workspace's Rust dependencies, but a PR that only changes the root `Cargo.toml` or `Cargo.lock` doesn't release Node. To release it, merge a second PR that **only changes files in `crates/node-litesvm`**, and end its squash commit message with the next Node version:

```
fix: update Rust dependencies

Release-As: 1.6.6
```

Don't put this footer on a commit that changes files outside `crates/node-litesvm`: it would set the Rust version too.

## Releasing

1. Every push to `master` updates the open release PR with the next versions and changelogs. If its CI runs are waiting for approval, approve them from the PR.
2. For a new Rust minor version, update the `litesvm@0.x` version in `README.md`.
3. Merge the release PR. The Release workflow creates the tags and GitHub releases, then publishes to crates.io and npm.

If publishing fails after a tag was created, run the **Release** workflow from `master` with that tag (for example `v0.18.6` or `node-v1.6.6`) as its input. It publishes from the tagged commit and skips versions that are already published. "Re-run failed jobs" also works; "Re-run all jobs" doesn't, because the release already exists. npm refuses to publish a stable version older than the current `latest`, so recover a failed Node release before shipping the next one.
