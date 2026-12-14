// Release tooling only. Never query registries from the installed plugin.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isExactVersion } from './ci-package.mjs';

const windows =
  'https://download.deepseek.com/dsh-desk/feeds/win-x64/stable.yml';
const npmTags =
  'https://registry.npmjs.org/-/package/@deepseek-ai%2fdsh/dist-tags';
const catalog = 'https://awesome-dsh-plugin.com/plugins.json';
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
      ok: entries.length === 1 && entries[0].version === pkg.version,
    },
  ];
  for (const [i, url] of indexes.entries()) {
    const plugins = feeds[i].plugins.filter((p) => p.name === pkg.name);
    const versions = plugins[0]?.versions ?? [];
    const matches = versions.filter((v) => v.version === pkg.version);
    const entry = matches[0] ?? versions[0];
    rows.push({
      url,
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

async function load(url) {
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(30000) });
    if (!response.ok) throw Error(`HTTP ${response.status}`);
    return url === windows ? await response.text() : await response.json();
  } catch (cause) {
    throw Error(`Cannot verify ${url}: ${cause.message}`, { cause });
  }
}

async function main(args) {
  const market = args[0] === '--market';
  if (
    args.length &&
    (!market ||
      args.length > 2 ||
      (args.length === 2 && !isExactVersion(args[1])))
  )
    throw Error(
      'Usage: check-compatibility.mjs [--market [published-version]]',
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
  const version = args[1] ?? source.version;
  const npm = `https://registry.npmjs.org/${source.name}/latest`;
  const [feed, tags, pkg] = await Promise.all([
    load(windows),
    load(npmTags),
    market ? load(npm) : source,
  ]);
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
    const [list, ...feeds] = await Promise.all([catalog, ...indexes].map(load));
    report.market = marketRows(pkg, list, ...feeds);
  }
  console.log(JSON.stringify(report, null, 2));
  if (report.market?.some((row) => !row.ok)) {
    console.error(
      'Market not synchronized. Recheck the catalog and the installed card; do not republish.',
    );
    process.exitCode = 1;
  }
}

if (
  process.argv[1] &&
  import.meta.url === pathToFileURL(resolve(process.argv[1])).href
)
  await main(process.argv.slice(2));
