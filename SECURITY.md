# Security

Please report security problems privately with
[Report a vulnerability](https://github.com/fyresmith/cottonrag/security/advisories/new),
not in a public issue. Fixes go into the latest release only.

Good to know: Cottonrag has no network code and needs no root or special macOS
permissions. On Linux it listens on a socket in your private runtime directory. The macOS
app is signed ad hoc and not notarized; each release includes `SHA256SUMS` for its files.
