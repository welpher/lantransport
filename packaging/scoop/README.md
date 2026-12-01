# Scoop

`lantransport.json` is generated from the assets of each release by
`scripts/update-packaging.mjs` and committed back to `main` by the Packaging
workflow. Do not edit it by hand.

It points at `LanTransport_<version>_x64-portable.zip`, which the Windows job of
the release workflow builds from the plain executable (Scoop installs from an
archive, not from the NSIS installer).

Install straight from `main`, no bucket needed:

```powershell
scoop install https://raw.githubusercontent.com/welpher/lantransport/main/packaging/scoop/lantransport.json
```
