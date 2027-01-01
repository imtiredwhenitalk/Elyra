# Elyra desktop privacy policy

Elyra stores account settings, cached mail and contact data on the device. Private keys and credentials use the configured local secret storage. Removing the application may leave local data and system keyring entries behind.

## Network connections

- Connecting an account sends authentication data and mail requests to the configured email or OAuth provider. That provider's privacy terms apply. Google and Microsoft publish their [Google privacy policy](https://policies.google.com/privacy) and [Microsoft privacy statement](https://privacy.microsoft.com/privacystatement).
- Signing in to Elyra Cloud sends account and workspace requests to the configured server. Hosted Mail exposes delivery addresses, times and message sizes to that operator. Personal Elyra E2EE protects the subject and body. Ordinary mail, shared mail and incoming SMTP messages can be read by the server operator. Ask the operator about retention and deletion.
- Windows update checks contact GitHub for release metadata. Automatic checks are on by default and can be disabled in **Settings → Updates**. Manual checks and downloads still contact GitHub. See [GitHub's privacy statement](https://docs.github.com/en/site-policy/privacy-policies/github-general-privacy-statement).
- External link scanning can submit link information to configured [VirusTotal](https://docs.virustotal.com/docs/privacy-policy) and [Google Safe Browsing](https://policies.google.com/privacy) services. Disable external scanning in Elyra Shield or leave those integrations disconnected.
- Opening remote content or following a link can disclose your IP address and request information to the destination. Windows WebView2 installation and maintenance are subject to [Microsoft's privacy statement](https://privacy.microsoft.com/privacystatement).

SignPath integration runs in release automation. Its input consists of Windows build artifacts and build provenance. No mailbox, Vault or local key data is required for release signing.

For questions, use the [project issue tracker](https://github.com/imtiredwhenitalk/Elyra/issues). Keep mail, credentials, private keys and account details out of public reports.
