# Release Process

[Desktop 0.6.18](release-notes/0.6.18.md) is the current stable release for Windows 11 x64. Desktop, helper and DSH were promoted on December 30, 2026. [Desktop 0.6.17](release-notes/0.6.17.md) is available for rollback.

[Version 0.6.14](release-notes/0.6.14.md) is an older stable release. Its desktop build came from `f021e029dc7f17350649fa083cbc42b8cf55c61e` and its helper from `fb02745a69098b90758c871eb6182a7844b42c23`. [Version 0.6.13](release-notes/0.6.13.md) used `94743e2b386ccefaa2140c48d5d79433976afc28` for both.

Give each major feature its own heading in the versioned notes, with an entry point, defaults and a concrete use case. Check the rendered “What's new” section on the GitHub Release. For corrections, edit the notes and existing release body. Compare the tag, Latest status, asset IDs, sizes and SHA-256 digests before and after. Never rebuild a release for documentation changes.

Keep version history in the release notes and GitHub Releases. On both the [English](../README.md) and [Chinese](../README.zh-CN.md) homepages, update the badge, downloads and release notes link. Keep the demo directly below the links. Fold new features into the illustrated overview and refresh affected screenshots in both languages. Check the rendered pages, including the expanded gallery and the DSH section.

Version 0.6.5 remains available as an older stable release with its own immutable assets and build source `57c52d8c4d3beed12fdc2b9ae1ba3a91bfa9fa16`.

DSH packages follow an independent [release process](#dsh-plugin-releases). The standalone desktop has two user acceptance points:

1. During daily `develop` work, acceptance normally stays in the host integration for faster iteration. Only when the user explicitly requests desktop synchronization, port the applicable shared behavior, preserve desktop-specific lifecycle and UI differences, build the current NSIS package, and give the user its absolute local path. Do not publish this build.
2. Before release, freeze a clean `main`, build the final version, publish those exact assets as a GitHub Pre-release, and have the user download and test the public installer and portable archive. While it remains a Pre-release, an explicitly requested same-version candidate refresh may replace the complete asset set; after promotion, the release is immutable.

## DSH plugin releases

[DSH 0.3.9](release-notes/dsh-0.3.9.md) supports Windows x64 DSH `0.4.0-rc.2` and bundles engine 0.6.18. [GitHub](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.9) and [npm](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.9) serve the same archive (7,483,274 bytes, SHA-256 `dc2ff0570ecd486327df548c53c687ce98fade1f89b19c28d7f26d01d1cd8f41`). [Trusted Publishing](https://github.com/ximizhou/convenient_window_free/actions/runs/52657561790) and an isolated installation from npm passed. The five community catalog sources still listed 0.3.7 at publication. See [installation instructions](../apps/dsh-plugin/README.md#安装).

[DSH 0.3.8](release-notes/dsh-0.3.8.md) is available on [GitHub](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.8). It supports DSH `0.4.0-rc.1` and the previously supported Windows x64 hosts, and bundles the 0.6.17 engine. The accepted archive is 7,463,912 bytes with SHA-256 `0a7bb26b3317a0c9ad9185c53fc347cf9ef67bfea87fcdb4457935b577382056`. npm 0.3.8 was not published, so use the fixed GitHub TGZ installation command in the release note.

[DSH 0.3.7](release-notes/dsh-0.3.7.md) is available on [GitHub](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.7) and [npm](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.7). It adds Windows x64 support for DSH 0.3.0-rc.5 with engine 0.6.16. Isolated checks passed for fresh installation, upgrade from 0.3.6, and sidebar loading after restart. The GitHub and npm archives match SHA-256 `d2af969a9739fe0713baf5aa7bca63520658ba3012c79b882c5ae4bc05dd8277`. All five community catalog sources listed 0.3.6 at publication.

[DSH 0.3.6](release-notes/dsh-0.3.6.md) is on [GitHub](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.6) and [npm](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.6). The accepted archive passed installation and upgrade on Windows DSH 0.3.0-rc.4. [Trusted Publishing](https://github.com/ximizhou/convenient_window_free/actions/runs/50493016876) verified the same archive. The community catalog still listed 0.3.5 at publication.

[DSH plugin 0.3.5](release-notes/dsh-0.3.5.md) is [available on GitHub](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.5) for Harness `0.3.0-rc.4` and `0.3.0-rc.3`. The [tested archive](testing.md#dsh-035-on-windows-x64) came from `b3ef80ae501cd022746fdc18f7487da9558cf23f` and contains the 0.6.15 engine. Size is 7,296,245 bytes and SHA-256 is `9b2ae562cd7d11d0b03f488e0c9cb94656e52972f179be25ffb490d5712dc10a`.

[DSH plugin 0.3.4](release-notes/dsh-0.3.4.md) is available on [GitHub](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.4). The 7,296,198-byte archive has SHA-256 `3414a3281b030b8aaf3b22f0fec3c951f50f00998c0f9f967c8453bae68df47d`. [Fresh installation and upgrade](testing.md#dsh-034-on-windows-x64) passed on DSH `0.3.0-rc.2`. Desktop `v0.6.15` remains Latest. As of December 15, npm still provides 0.3.3.

[DSH plugin 0.3.3](release-notes/dsh-0.3.3.md) adds support for DeepSeek Harness `0.3.0-rc.2` with the same `0.6.14` engine. The [GitHub release](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.3) points to `8b48a1b0ca4b87b3f7aeb5cce0da0e7126413d0b`. Its 7,253,010-byte archive has SHA-256 `9e16dd53f36cb7e910858d8f0f58e9c20f253309c472fa68ac1d5cd3f02b1e87`. [Fresh installation and upgrade from 0.3.2 on rc.1](testing.md#dsh-033-on-windows-x64) passed without a version exemption. Desktop `v0.6.14` remained Latest at that time.

On December 18, 2026 at 07:23 UTC, [npm 0.3.5](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.5) became `latest` through [Trusted Publishing](https://github.com/ximizhou/convenient_window_free/actions/runs/50247173504). The [provenance record](https://registry.npmjs.org/-/npm/v1/attestations/dsh-convenient-window@0.3.5) matched the workflow and the archive SHA-512. Anonymous downloads from GitHub and npm matched the accepted SHA-256. An isolated DSH `0.3.0-rc.4` profile installed the package from the npm registry with an empty cache. All 27 files matched.

On December 14, 2026 at 11:36:36 UTC, [npm 0.3.3](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.3) became `latest` via [Trusted Publishing](https://github.com/ximizhou/convenient_window_free/actions/runs/49276383082). The [provenance record](https://registry.npmjs.org/-/npm/v1/attestations/dsh-convenient-window@0.3.3) identifies the publishing workflow at `c266ce593ebac1f53ce805c249b66744e65399f6`. The upload succeeded, but the initial download check timed out. A [read-only check](https://github.com/ximizhou/convenient_window_free/actions/runs/49278177462) confirmed the same archive without another upload. At 11:37 UTC all five community catalog sources still listed `0.3.1`. Use the versioned install command in the release notes until the catalog refreshes.

Publish stable packages from [publish-dsh.yml](../.github/workflows/publish-dsh.yml) on `main` using the npm Trusted Publisher bound to this repository and the `production` environment. Dispatch `verify` with the accepted version (without `dsh-v`) and archive SHA-256. Confirm the build commit and supported hosts in the log, then dispatch `publish` with the same inputs. Only the publish job requests an OIDC identity. It submits the verified stable GitHub archive unchanged with `--provenance --ignore-scripts`.

The provenance statement identifies the publishing workflow commit; the release manifest and tag identify the original build. Never repack or store an npm token. If publication is interrupted, verify the registry first. A repeat run checks an existing matching `latest` without publishing again. Before a new upload, both jobs compare the accepted package's `engines.dsh` against the newest upstream stable or RC release, the Windows stable feed and the npm host tags. If any target is missing, stop and test the new host before preparing a new candidate.

For every adapter update, run `npm run check:compat` in `apps/dsh-plugin` before testing and again before publishing. The Windows stable feed can be newer than npm's `latest`. Check upstream release candidates and test the actual package on the current Windows build. After publishing to `latest`, run `npm run check:market` and verify the discovery and installed views separately from activation. A stale catalog is a pending distribution check, not a reason to overwrite or republish the package. See the [maintainer checklist](../apps/dsh-plugin/README.md#维护者).

[DSH plugin 0.3.2](release-notes/dsh-0.3.2.md) ships engine `0.6.14`. The [GitHub release](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.2) was promoted in place on December 14, 2026, keeping desktop `v0.6.14` as Latest. The tag points to `f021e029dc7f17350649fa083cbc42b8cf55c61e`. The 7,252,898-byte archive has SHA-256 `cf96f828ccab73be6eccfa67b90e3214dff88d1fbc8f03f890079e3b9f857649`. We verified installation, upgrade from 0.3.1, restart and removal in an isolated Windows x64 profile on DSH `0.3.0-rc.1`.

On December 14, 2026 at 09:05:36 UTC, [npm 0.3.2](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.2) became `latest` via [GitHub Actions](https://github.com/ximizhou/convenient_window_free/actions/runs/49249987360) using Trusted Publishing. `beta` stayed at `0.2.0-beta.3`. The [provenance record](https://registry.npmjs.org/-/npm/v1/attestations/dsh-convenient-window@0.3.2) identified the workflow and archive SHA-512. The anonymous download matched GitHub, and an isolated installation from npm on `0.3.0-rc.1` matched all 27 files. At 09:11 UTC the five community catalog sources still listed `0.3.1`. The Windows feed and npm `next` already offered [DSH 0.3.0-rc.2](https://github.com/deepseek-ai/deepseek-harness/releases/tag/dsh-v0.3.0-rc.2), which plugin 0.3.2 does not declare or verify.

[DSH plugin 0.3.1](release-notes/dsh-0.3.1.md) adds DSH `0.3.0-rc.1` support while retaining `0.2.2-rc.1` and `0.2.2-rc.5`. It ships the unchanged `0.6.13` helper. The [GitHub release](https://github.com/ximizhou/convenient_window_free/releases/tag/dsh-v0.3.1) points to the accepted build `7bd15025568bd84bc5271267ad5901e7dc55e02f`. Its 7,248,399-byte archive matches [npm 0.3.1](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.1) and has SHA-256 `dddfbbf347368a4966dce8440d5c134c32fe545f43ab7ecbde364c2eb44b4e79`.

On December 13, 2026, npm `latest` moved to `0.3.1` and `beta` stayed on `0.2.0-beta.3`. Anonymous downloads from npm and GitHub matched the accepted package. Installation from the official npm registry in a fresh DSH `0.3.0-rc.1` desktop profile verified the sizes and SHA-256 hashes of all 27 files. Both community discovery indexes still listed `0.2.1` at 11:01 UTC. Use the [versioned installation instructions](../apps/dsh-plugin/README.md#安装).

Two checks matter after publishing. Wait for the exact npm version to resolve before requesting the tarball: a cached 404 on the ordinary URL lasted five minutes even after the tag changed. Verify that URL and a clean install before declaring success. In profiles with multiple plugins, a rejected dependency can roll back the entire transaction. Check the final installation result and the installed version, not just the package manager's additions.

The DSH package is released as `dsh-convenient-window` under its own version and `dsh-v<version>` GitHub tag. [Version 0.3.0](release-notes/dsh-0.3.0.md) bundles engine `0.6.13` and declares support for DSH `0.2.2-rc.1 || 0.2.2-rc.5`. Its GitHub tag `dsh-v0.3.0` points to `66b75439e4820ab962f086b0fa7f05e44ca46f74`. The 7,247,584-byte archive has SHA-256 `1cdea8a8c4bc3598023e1e84eaeefefa3a7efbc6f4394de1b73b4c1fd6eaabc1`. Desktop `v0.6.13` stays Latest on GitHub.

On December 13, 2026 at 03:26:51 UTC, [npm published 0.3.0](https://www.npmjs.com/package/dsh-convenient-window/v/0.3.0). `latest` moved from `0.2.1` to `0.3.0`; `beta` remained `0.2.0-beta.3`. Anonymous downloads from npm and GitHub matched the accepted archive byte-for-byte. Installing from the official npm registry in a fresh DSH `0.2.2-rc.5` desktop profile verified the sizes and SHA-256 hashes of all 27 files. At 03:30 UTC both community discovery indexes still listed `0.2.1`. Use the [versioned install command](../apps/dsh-plugin/README.md#安装) to install `0.3.0` directly.

Version `0.2.1` bundles the pinned `0.6.12` engine, declares Windows x64 / DSH `0.2.2-rc.1 || 0.2.2-rc.5` compatibility, uses the system language by default without overwriting saved preferences, and adds host lifecycle and persistence hardening. The previously released `0.2.0` bundles engine `0.6.12` (`0.2.2-rc.5` only) and `0.2.0-beta.3` bundles engine `0.6.11`. Keep the standalone desktop as the repository's Latest release, including when a DSH release is published or promoted; use explicit DSH tags for downloads.

Build and test the adapter, native host and final tarball using the [plugin guide](../apps/dsh-plugin/README.md#维护者). Publish the exact accepted tarball to GitHub and npm, then compare anonymous downloads and verify installation in a fresh DSH profile. A published npm version cannot be replaced, including a beta: changed package contents require a new version. Documentation-only improvements do not require repacking, moving tags or republishing.

On December 2, 2026, the user accepted the 0.2.1 archive built from `00a2d80bb217f8dd5444cd0f9dc91c0f78b9ea94`, including PR #36. After merging the contribution, the existing GitHub pre-release was refreshed with that exact accepted archive and its manifest/checksums, all three anonymous downloads were verified, and `dsh-v0.2.1` was promoted to stable. The archive is 6,369,098 bytes, SHA-256 `85c2ac77f51c1378edd94f793442ec9244a9a6f42891e4fc2f911233cd891b23`; the tag points to its build commit. Desktop `v0.6.12` remained Latest at that time. This final archive supersedes the earlier `56f194d` candidate; existing 0.2.1 candidate installations should remove and re-add the package to avoid same-version caching.

npm published the same archive on December 2, 2026 at 09:17:22 UTC. At that time `latest` pointed to `0.2.1`; `beta` remained `0.2.0-beta.3`. An anonymous npm download matched the accepted and GitHub archives byte-for-byte, and installation from the official npm registry in a fresh isolated DSH profile verified all 27 files. The community discovery indexes still advertised 0.2.0 at this check; use the explicit npm version until their next refresh.

Publisher authentication reuses the existing npm web flow: `npm login --auth-type=web --registry=https://registry.npmjs.org/`, then publish the accepted tarball and complete npm's separate browser publishing confirmation. A noninteractive shell may print the official URL without opening it, so explicitly surface/open the fresh URL and wait for the publisher. No manually created long-lived token is needed for this flow. An expired confirmation can return 404; retry that authentication stage instead of rebuilding or resubmitting an already successful publication. The CLI's processing receipt is not availability evidence: verify the registry version, tags, anonymous archive and installation before declaring completion.

The release-page body is maintained in [DSH 0.3.0 notes](release-notes/dsh-0.3.0.md); [0.2.1 notes](release-notes/dsh-0.2.1.md), [0.2.0 notes](release-notes/dsh-0.2.0.md) and [beta.3 notes](release-notes/dsh-0.2.0-beta.3.md) retain previous release identities. Use explicit package versions or pinned GitHub archives for reproducible installation. GitHub release availability, npm publication and market availability are separate states. Publish the accepted archive unchanged after verification, then verify the actual npm target and market index.

Once listed, ordinary upgrades are picked up by the community's daily npm probe. Check the market once when publishing a plugin version or promoting it, not on a schedule. Run `npm run check:market -- <published-version>` against the confirmed npm `latest`. A GitHub pre-release does not move that tag: test its downloaded TGZ separately. Compare the website catalog and index, the CDN index and both files in the verified npm catalog archive. Confirm the install target, compatibility label and activation separately. See [market guidance](../apps/dsh-plugin/README.md#发布与市场收录).

## Develop Acceptance

Desktop packaging is not repeated for every host-integration change. When desktop synchronization is requested, build the current package and relevant lifecycle gates, then hand off the exact installer with its version, source commit, size and SHA-256. Local acceptance is not release evidence and does not consume a tag.

For a coordinated desktop and adapter release, run `npm run stage:helper -- <downloaded-release-directory>` in `apps/dsh-plugin` first. Pass `-UsePinnedHelper` to `scripts/build-desktop.ps1` to verify and bundle those exact runtime bytes instead of linking another executable. `-SerialFrontend` runs the same frontend tests one worker at a time on memory-constrained machines.

For a new local candidate, select a separate output directory to preserve existing artifacts. This placeholder must be replaced with the actual candidate name:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/build-desktop.ps1 -ArtifactsDir artifacts/<candidate>
powershell -NoProfile -ExecutionPolicy Bypass -File scripts/audit-desktop-artifacts.ps1 -ArtifactsDir artifacts/<candidate>
```

`-ArtifactsDir` is restricted to this repository's `artifacts/` tree. The installer, manifest, checksums and portable output belong in the same selected directory. Runtime and install gates must explicitly select that output; default npm scripts target root artifacts. See [packaging tests](testing.md#local-gates). An expected path or an older package's result does not prove a current build.

The portable ZIP keeps a versioned ASCII filename for release identity, while the archive contains a stable top-level `ConvenientWindow-portable` directory. This lets users replace the files in one directory during a portable upgrade. Portable application data remains under the current user's Local AppData directory, so the program directory is not the settings store.

An integration may retain its existing immutable published download allow-list while exercising a newly built development helper. `scripts/version-audit.ps1 -DevelopmentOnly -HelperAssetsPath <published-helper-assets.json>` excludes only that explicitly supplied published manifest from source-version equality and labels it as such. This is a development source check, not release freezing or a hash/asset acceptance check. Without `-DevelopmentOnly`, the default strict version comparison is unchanged. Never pass the development switch to the final release-freeze gate or fabricate new URLs/hashes before publication.

Existing user installations must remain intact during automatic local preparation. The user performs installation/upgrade acceptance; automatic installer gates run only in isolated accounts/CI without existing product registrations or processes.

Local preparation publishes nothing and does not advance the stable branch. Update release notes for the actual candidate; automated results and artifact identities must be recorded only after verification. UAC, mixed-DPI/multi-monitor behavior and taskbar restoration still require real-machine acceptance.

## Prepare Final Online Acceptance

1. Merge the accepted source into `main` and push it.
2. Confirm `package.json`, `apps/desktop/package.json`, and `apps/desktop/src-tauri/tauri.conf.json` declare the same version.
3. From a clean `main` that exactly matches `origin/main`, run the complete package and lifecycle gates:

```powershell
npm run desktop:build
node scripts/helper-instance-smoke.mjs apps/desktop/src-tauri/resources/helper/magic-corners-helper.exe
npm run desktop:runtime-smoke
npm run desktop:runtime-conflict-smoke
npm run desktop:runtime-force-kill-smoke
npm run desktop:install-smoke
npm run desktop:audit
```

`desktop:build` records the source commit and dirty state in `artifacts/artifact-manifest.json`. It also generates `THIRD-PARTY-NOTICES.txt` from the installed npm production tree and the locked Windows Cargo dependency graphs; missing or unauditable license text stops the build. A release candidate is invalid unless `dirty` is `false`, the source commit equals `main`, `SHA256SUMS` matches the installer and portable archive, and both package types contain the project `LICENSE` plus the generated third-party notices.

## Publish And Accept

Create the public Pre-release:

```powershell
npm run desktop:publish:pre
```

The command uploads only the NSIS installer, portable ZIP, manifest, and checksums, then anonymously downloads every asset and recomputes its SHA-256. For an active Pre-release, use the explicit `-ReplacePreRelease` path to replace the complete same-version candidate; the command refuses to replace a stable release or an unknown state. Public asset names must remain ASCII so Windows PowerShell 5.1 and the GitHub API compare the same exact names. Test the downloaded installer, uninstall flow, and portable ZIP on Windows 11 x64. The current binaries are unsigned, so an unknown-publisher or SmartScreen warning is expected and must not be described as a trusted signature.

If acceptance succeeds, promote the existing release in place:

```powershell
npm run desktop:release:promote
```

Promotion verifies the remote asset set and hashes again, then changes only the GitHub release state from Pre-release to stable. It does not rebuild or upload files. If acceptance fails while the release is still a Pre-release, refresh the same-version candidate with `-ReplacePreRelease`, then make users download it again. Once promoted, the release and its assets are immutable; any later binary change requires a new patch version and tag.
