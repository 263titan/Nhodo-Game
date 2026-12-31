# Release and delivery process

## Versioning

The engine crate uses semantic versioning. Update `crates/nhodo-core/Cargo.toml` before tagging. The release workflow rejects a tag whose version does not exactly match the crate version.

- Patch: compatible bug fixes.
- Minor: backwards-compatible features.
- Major: breaking public API or serialized replay/profile format changes.

Do not publish a production release while the crate is marked `UNLICENSED`. Select and review a project license first.

## Creating a release

1. Merge changes to `main` after all required quality and security checks pass.
2. Update the crate version and changelog/release notes.
3. Confirm the rules profile and replay format compatibility.
4. Create and push an annotated tag such as `v0.2.0`.
5. The release workflow tests and builds Linux, macOS and Windows packages, uploads per-platform archives, creates a source archive, calculates SHA-256 checksums and generates GitHub build-provenance attestations.
6. Verify downloaded artifacts and the GitHub release page before announcing the release.

A release workflow dispatch can rebuild an existing tag. It does not bypass the tag-to-crate-version check.

## Artifacts

CI artifacts are temporary diagnostic/build outputs. Release assets are versioned distributions intended for users. The native library and Cargo crate are experimental until the public API and ABI are stabilized.

## GitHub Pages

The Pages workflow publishes the static project documentation from the MkDocs configuration, `docs/` and the version-controlled Markdown sources. In repository Settings → Pages, select **GitHub Actions** as the build and deployment source before the first deployment.
