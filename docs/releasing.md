# Releasing

Releases are cut by [release-please](https://github.com/googleapis/release-please) from the
conventional commits on `main` (the squash-merged PR titles). DECISIONS.md (0004) records why.

## How it works

1. Every push to `main` runs the `release-please` workflow. It opens, or updates, one **release
   PR** titled `chore(main): release X.Y.Z`, with the next version computed from the commits
   since the last tag. While the version is below 1.0, a `feat` bumps the minor and a `fix` the
   patch; a breaking change (`feat!:` or a `BREAKING CHANGE:` footer) also bumps the minor.
2. The release PR bumps every version at once:
   - the Rust workspace (`Cargo.toml`) and the `engine` and `mcp-server` entries of `Cargo.lock`;
   - `pyproject.toml` and the `etf-replication-agent` entry of `uv.lock`;
   - `web/package.json`;
   - `.release-please-manifest.json`, release-please's own record of the current version.

   The lockfiles are bumped too, so `cargo build --locked` and `uv sync --locked` keep passing.
3. **Before merging it**, move the release notes in [CHANGELOG.md](../CHANGELOG.md): rename
   `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD` and add a new, empty `## [Unreleased]` above
   it. Push that commit to the release PR's branch. release-please does not write the CHANGELOG
   (`skip-changelog`): the hand-written bullets stay the release notes.
4. Squash merge the release PR. release-please then tags `vX.Y.Z` and creates the GitHub
   release. The tag starts the **Release images** workflow, which publishes the Docker images to
   GHCR ([deployment.md](deployment.md)).

## The token

A PR or a tag created with the workflow's default `GITHUB_TOKEN` starts no other workflow. So
with the default token, the release PR never gets its required checks (`ci-pass`), and the tag
does not start Release images.

Add a repository secret `RELEASE_PLEASE_TOKEN`: a fine-grained personal access token limited to
this repository, with **Contents** and **Pull requests** set to read and write. The workflow
uses it when it exists and falls back to `GITHUB_TOKEN` otherwise.

## The first release

No version has been tagged yet: the manifest starts at `0.0.0`, so the first release PR proposes
`0.1.0` (the version already in the files) and covers the whole history.
