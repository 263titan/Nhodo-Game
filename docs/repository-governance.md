# Repository governance and required checks

Automation is present in the repository, but GitHub branch protection is a repository setting and cannot be enabled by a workflow running with ordinary read-only CI permissions.

## Protect `main`

In GitHub repository Settings → Rules → Rulesets (or Branches → Branch protection rules), create a ruleset targeting `main`:

- Require pull requests before merging.
- Require the latest commit to pass status checks.
- Require all applicable checks below.
- Require conversation resolution.
- Block force pushes and branch deletion.
- Do not allow bypass for routine bot or personal pushes; keep emergency bypass limited to repository administrators.
- Enable automatic deletion of merged head branches if desired.

The checks to require are:

- `Native checks (ubuntu-latest)`
- `Native checks (macos-latest)`
- `Native checks (windows-latest)`
- `WebAssembly compile check`
- `Rust dependency audit`
- `Dependency and license policy`
- `CodeQL static analysis`
- `dependency-review`

Check names can vary if workflow job names change. Select the actual checks reported by the latest completed pull request run.

## Permissions

Workflows should start with read-only repository permissions and grant write permissions only to the release or Pages deployment job that needs them. Never place long-lived credentials in repository files or workflow variables. Use GitHub environment protection for production release/deployment approvals when required.

## Release readiness

Do not create a public stable release until:

- all required checks are green;
- the crate license is selected and reviewed (the crate currently declares `UNLICENSED`);
- the public API and replay/profile compatibility policy are documented;
- rules profiles intended for public play have cultural provenance and review.
