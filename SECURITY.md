# Security policy

## Supported versions

serge is a 0.x preview. It has not been reviewed for production use, and the
code has had no security audit.

| Version | Security fixes |
|---|---|
| The latest 0.1.x release | Yes |
| Earlier releases and prereleases | No |

hyve, orbic and serge are released together at the same version and pin each
other exactly, so moving to a release with a fix means upgrading all three
together.

## Reporting a vulnerability

Do not open a public issue or pull request for a vulnerability.

Use GitHub's private vulnerability reporting: the Security tab of this
repository, Report a vulnerability.

Please include:

- the affected crates and versions, or the commit;
- the target where it shows (web, desktop OS, iOS, Android) and how you built
  it;
- what an attacker can do, and what they need first;
- the steps or a minimal project that reproduces it;
- whether the issue is already public anywhere.

If the problem is in hyve or orbic rather than serge, report it in that
repository instead.

There is no bug bounty.
