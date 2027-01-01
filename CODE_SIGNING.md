# Code signing policy

Elyra is an [MIT-licensed](LICENSE) Windows and Linux mail client. The Windows signing integration is staged. This page does not certify any existing download or imply acceptance by SignPath Foundation.

## Windows releases

The workflow starts with no repository permissions. The build job reads source and uploads the binaries. The signing job reads repository contents and Actions artifacts, packages the installers and uses signing credentials only in the relevant steps. Only the publish job can write repository contents. It downloads the final artifact by ID without checking out source. A manual SignPath rehearsal skips publication.

The [Windows workflow](.github/workflows/release.yml) builds from repository source on GitHub-hosted runners. When SignPath is enabled, the workflow requests Authenticode signatures for the application and launcher first, then for the MSI and NSIS installers. Each set must have a valid timestamped signature from the configured publisher before the release can proceed. In-app update signatures use a separate Tauri key.

Use the [official releases](https://github.com/imtiredwhenitalk/Elyra/releases). In Windows, open **Properties → Digital Signatures → Details** on the downloaded file. Check the publisher and signature status before installation. If the tab is absent, treat the file as unsigned. SHA-256 checksums alone do not identify a publisher.

## Roles and review

[@imtiredwhenitalk](https://github.com/imtiredwhenitalk) confirmed sole human responsibility for all three roles. External contributions receive maintainer review. The maintainer's own work has no independent second reviewer. Codex and CI can assist with checks, but neither can act as a human reviewer or approve signing.

| Responsibility | Responsible maintainer |
| --- | --- |
| Author with direct write access | [@imtiredwhenitalk](https://github.com/imtiredwhenitalk) |
| Reviewer for external contributions | [@imtiredwhenitalk](https://github.com/imtiredwhenitalk) |
| Approver for each signing request | [@imtiredwhenitalk](https://github.com/imtiredwhenitalk) |

Before production signing, require MFA for repository and signing access. The maintainer must check the commit, tag, workflow run and expected files before approving each request in SignPath. The workflow token may submit requests only. Role assignment does not imply SignPath approval or an independent security audit.

See the [privacy policy](PRIVACY.md) and [maintainer setup](infrastructure/signpath/README.md).
