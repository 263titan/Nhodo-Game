# Security policy

## Supported versions

Security fixes are developed against the latest version on the `main` branch. Once versioned releases begin, the latest stable release will be the supported distribution unless a security advisory states otherwise.

## Reporting a vulnerability

Please do not open public issues for suspected vulnerabilities. Use GitHub's private vulnerability reporting for this repository. Include affected commit or release, reproduction steps, impact, and any suggested mitigation. Avoid sharing exploit details publicly before a fix is available.

## Automated controls

Pull requests and scheduled workflows run Rust dependency advisories, dependency/license policy checks, and CodeQL analysis. Release builds produce provenance attestations and SHA-256 checksums.
