# Code signing policy

Elyra is an [MIT-licensed](LICENSE) Windows and Linux mail client. The Windows signing integration is staged. This page does not certify any existing download or imply acceptance by SignPath Foundation.

## Windows releases

The [Windows workflow](.github/workflows/release.yml) builds from repository source on GitHub-hosted runners. When SignPath is enabled, the workflow requests Authenticode signatures for the application and launcher first, then for the MSI and NSIS installers. Each set must have a valid timestamped signature from the configured publisher before the release can proceed. In-app update signatures use a separate Tauri key.

Use the [official releases](https://github.com/imtiredwhenitalk/Elyra/releases). In Windows, open **Properties → Digital Signatures → Details** on the downloaded file. Check the publisher and signature status before installation. If the tab is absent, treat the file as unsigned. SHA-256 checksums alone do not identify a publisher.

## Roles and review

The [project repository](https://github.com/imtiredwhenitalk/Elyra) is maintained under [@imtiredwhenitalk](https://github.com/imtiredwhenitalk). The signing roles below are proposed pending confirmation by the maintainer.

| Responsibility | Proposed member |
| --- | --- |
| Author with direct write access | [@imtiredwhenitalk](https://github.com/imtiredwhenitalk) |
| Reviewer for external contributions | [@imtiredwhenitalk](https://github.com/imtiredwhenitalk) |
| Approver for each signing request | [@imtiredwhenitalk](https://github.com/imtiredwhenitalk) |

Before production signing, confirm these assignments, require MFA for project and signing access, and review external contributions. Approvers must check the commit, tag, workflow run and expected file list for each request. The workflow token may submit requests only.

See the [privacy policy](PRIVACY.md) and [maintainer setup](infrastructure/signpath/README.md).
