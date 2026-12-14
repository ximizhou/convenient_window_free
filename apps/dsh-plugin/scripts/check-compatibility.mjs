// Release tooling only. Never query registries from the installed plugin.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isExactVersion } from './ci-package.mjs';

const windows =
  'https://download.deepseek.com/dsh-desk/feeds/win-x64/stable.yml';
const npmTags =
  'https://registry.npmjs.org/-/package/@deepseek-ai%2fdsh/dist-tags';
const catalog = 'https://awesome-dsh-plugin.com/plugins.json';
const listing =
  'https://github.com/ximizhou/convenient_window_free/tree/main/apps/dsh-plugin';
const registry = 'https://registry.npmjs.org';
const scheduledBuild =
  'https://api.github.com/repos/awesome-dsh-plugin/awesome-dsh-plugin/actions/workflows/build-site.yml/runs?event=schedule&per_page=1';
const indexes = [
  'https://awesome-dsh-plugin.com/index.json',
  'https://cdn.jsdelivr.net/npm/dsh-plugin-catalog/index.json',
];

export function checkHosts(range, feed, tags) {
  // The Windows stable channel can ship an RC ahead of npm's `latest`.
  const desktop = /^version:[ \t]*(['"]?)([^'"\s]+)\1[ \t]*\r?$/m.exec(
    feed,
  )?.[2];
  const targets = { windows: desktop, latest: tags.latest };
  if (Object.hasOwn(tags, 'next')) targets.next = tags.next;
  const pins = range?.split('||').map((v) => v.trim());
  assert(
    pins?.every(isExactVersion),
    'engines.dsh must list exact, reviewed versions',
  );
  for (const [channel, version] of Object.entries(targets)) {
    assert(
      isExactVersion(version),
      `Invalid or missing DSH version: ${channel}`,
    );
    assert(
      pins.includes(version),
      `DSH ${channel} ${version} missing from engines.dsh (${range}). Test the host before adding it.`,
    );
  }
  return targets;
}

export function marketRows(pkg, list, ...feeds) {
  // dshmarket resolves the installed card's chip using the catalog version,
  // not necessarily the version displayed at the top of that card.
  const entries = list.plugins.filter((p) => p.npm === pkg.name);
  const rows = [
    {
      url: catalog,
      version: entries[0]?.version ?? null,
      entry: entries[0]?.url ?? null,
      ok:
        entries.length === 1 &&
        entries[0].url === listing &&
        entries[0].version === pkg.version,
    },
  ];
  for (const [i, feed] of feeds.entries()) {
    const plugins = feed.plugins.filter((p) => p.name === pkg.name);
    const versions = plugins[0]?.versions ?? [];
    const matches = versions.filter((v) => v.version === pkg.version);
    const entry = matches[0] ?? versions[0];
    rows.push({
      url: indexes[i],
      version: entry?.version ?? null,
      dsh: entry?.engines?.dsh ?? null,
      ok:
        plugins.length === 1 &&
        matches.length === 1 &&
        entry.engines?.dsh === pkg.engines.dsh,
    });
  }
  return rows;
}

export function followUp(rows, publishedAt, run) {
  if (
    rows.length !== 5 ||
    rows.some(
      (row) => row.version == null || ('entry' in row && row.entry !== listing),
    )
  )
    return 'check-listing';
  if (rows.every((row) => row.ok)) return 'verify-ui';
  if (rows.some((row) => row.ok)) return 'check-distribution';
  const start = Date.parse(run?.created_at);
  const published = Date.parse(publishedAt);
  if (!Number.isFinite(start) || !Number.isFinite(published))
    return 'check-build';
  if (start <= published) return 'await-next-build';
  if (
    ['requested', 'queued', 'pending', 'in_progress', 'waiting'].includes(
      run.status,
    )
  )
    return 'await-build';
  if (run.status !== 'completed') return 'check-build';
  return run.conclusion === 'success'
    ? 'request-targeted-refresh'
    : 'check-build';
}

// A dist-tag can move long after the original version was uploaded.
export function recentRelease(packument, now = Date.now()) {
  const version = packument['dist-tags']?.latest;
  assert(isExactVersion(version), 'Invalid npm latest');
  const published = Date.parse(packument.time?.[version]);
  const modified = Date.parse(packument.time?.modified);
  assert(
    Number.isFinite(published) && Number.isFinite(modified),
    'Missing npm timestamps',
  );
  return now - Math.max(published, modified) <= 7 * 86400000 ? version : null;
}

async function load(url, binary = false) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(30000) });
    if (!response.ok) throw Error(`HTTP ${response.status}`);
    if (binary) return await response.bytes();
    return url === windows ? await response.text() : await response.json();
  } catch (cause) {
    throw Error(`Cannot verify ${url}: ${cause.message}`, { cause });
  }
}

// dshmarket also reads plugins.json from this npm package. Check the actual
// published copy, not only the website or the CDN's cached index.
async function readCatalogPackage(pkg) {
  const { version, dist } = await load(`${registry}/dsh-plugin-catalog/latest`);
  assert(isExactVersion(version), 'Invalid catalog version');
  const url = `${registry}/dsh-plugin-catalog/-/dsh-plugin-catalog-${version}.tgz`;
  assert.equal(dist.tarball, url);
  const bytes = await load(url, true);
  assert.equal(
    `sha512-${createHash('sha512').update(bytes).digest('base64')}`,
    dist.integrity,
  );
  const member = (file) =>
    JSON.parse(
      execFileSync('tar', ['-xOzf', '-', `package/${file}`], {
        input: bytes,
        windowsHide: true,
        maxBuffer: 48 * 1024 * 1024,
        timeout: 15000,
      }),
    );
  const files = ['plugins.json', 'index.json'];
  return marketRows(pkg, ...files.map(member)).map((row, i) => ({
    ...row,
    url: `${url}#package/${files[i]}`,
  }));
}

async function main(args) {
  const market = args[0] === '--market';
  const recent = args[1] === '--recent';
  if (
    args.length &&
    (!market ||
      args.length > 2 ||
      (args.length === 2 && !recent && !isExactVersion(args[1])))
  )
    throw Error(
      'Usage: check-compatibility.mjs [--market [published-version | --recent]]',
    );
  const source = JSON.parse(
    await readFile(new URL('../package.json', import.meta.url)),
  );
  const lock = JSON.parse(
    await readFile(new URL('../package-lock.json', import.meta.url)),
  );
  assert.equal(
    lock.packages[''].engines?.dsh,
    source.engines.dsh,
    'Lockfile engines.dsh differs from source',
  );
  const npm = `${registry}/${source.name}`;
  const packument = market ? await load(npm) : null;
  const version = recent
    ? recentRelease(packument)
    : (args[1] ?? source.version);
  if (version === null) {
    console.log(JSON.stringify({ next: 'skip-no-recent-change' }));
    return;
  }
  if (market)
    assert.equal(
      packument['dist-tags'].latest,
      version,
      `Expected npm latest ${version}`,
    );
  const pkg = market ? packument.versions[version] : source;
  assert(pkg, `Missing npm metadata for ${version}`);
  assert.equal(pkg.name, source.name);
  assert.equal(
    pkg.version,
    version,
    `Expected npm latest ${version}, got ${pkg.version}`,
  );
  if (version === source.version)
    assert.equal(
      pkg.engines?.dsh,
      source.engines.dsh,
      'npm engines.dsh differs from source',
    );
  const [feed, tags] = await Promise.all([load(windows), load(npmTags)]);
  const hosts = checkHosts(pkg.engines?.dsh, feed, tags);
  const report = {
    checkedAt: new Date().toISOString(),
    name: pkg.name,
    version,
    engines: pkg.engines,
    hosts,
    sources: { windows, npmTags },
  };
  if (market) {
    report.sources.npm = npm;
    report.publishedAt = packument.time?.[version];
    const [packaged, list, ...feeds] = await Promise.all([
      readCatalogPackage(pkg),
      load(catalog),
      ...indexes.map((url) => load(url)),
    ]);
    report.market = [...marketRows(pkg, list, ...feeds), ...packaged];
    if (report.market.some((row) => !row.ok)) {
      report.sources.scheduledBuild = scheduledBuild;
      try {
        const run = (await load(scheduledBuild)).workflow_runs[0];
        if (run)
          report.build = {
            created_at: run.created_at,
            status: run.status,
            conclusion: run.conclusion,
            url: run.html_url,
          };
      } catch (error) {
        report.buildError = error.message;
      }
    }
    report.next = followUp(report.market, report.publishedAt, report.build);
    if (report.next === 'request-targeted-refresh') {
      report.maintainerRequest = {
        target_repo: listing,
        issue:
          'https://github.com/awesome-dsh-plugin/awesome-dsh-plugin/issues/new?template=list-problem.yml',
        detail: `Please refresh ${listing}. npm latest: ${pkg.name}@${version}; engines.dsh: ${pkg.engines.dsh}. Catalog: ${report.market[0].version}. Scheduled build: ${report.build.url}.`,
      };
    }
  }
  console.log(JSON.stringify(report, null, 2));
  if (report.market?.some((row) => !row.ok)) {
    console.error(`Market not synchronized: ${report.next}. Do not republish.`);
    // The scheduled workflow treats normal upstream queueing as a warning.
    process.exitCode =
      recent && ['await-next-build', 'await-build'].includes(report.next)
        ? 2
        : 1;
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href
)
  await main(process.argv.slice(2));
