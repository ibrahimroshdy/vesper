# Security policy

## Supported versions

Every push to `main` is a release, so a fix ships in the next one. Only the latest release is
supported: upgrade to it.

## Reporting a vulnerability

**Please don't open a public issue, discussion or pull request for a security problem.**

Report it through GitHub's **private vulnerability reporting**: on this repository's page, open
the **Security** tab and choose **Report a vulnerability**. Only you and the maintainer see the
report. GitHub's own walkthrough:
[Privately reporting a security vulnerability](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability).
There is no security email address.

Include what you found, the version (`vesper version`, the panel's Settings, or
`/api/v1/health` on a running hub), how to reproduce it, and what an attacker could do with it.
You'll get an acknowledgement, then a fix or a reasoned answer; we'll agree a disclosure date with
you and credit you in the release notes unless you prefer not to be.

Vesper is self-hosted: there is no Vesper-run service to test against. Test on your own hub and
screens, never on someone else's.
