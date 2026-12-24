// The deploy files in deploy/ and the pages that show them say the same thing, and agree with the
// image: the example config is one file in two places (Compose mounts deploy/dashboard.yaml,
// Kustomize needs its own copy), the Compose page shows deploy/compose.yaml as it is, the config
// page shows the example as it is, and the port, the volumes and the user are the Dockerfile's.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

const site = join(dirname(fileURLToPath(import.meta.url)), '..');
const repo = join(site, '..');
const read = (rel) => readFileSync(join(repo, rel), 'utf8');
const docs = (rel) => read(join('docs-site/src/content/docs', rel));

/** The text after a file's leading comment block. */
const body = (text) => text.replace(/^(#.*\n)+\n?/, '');

/** Every fenced block of one language on a page. */
const blocks = (page, lang) => [...page.matchAll(new RegExp('```' + lang + '\\n([\\s\\S]*?)```', 'g'))].map((m) => m[1]);

test('the example config is the same file for Compose and for Kubernetes', () => {
  assert.equal(read('deploy/kubernetes/dashboard.yaml'), read('deploy/dashboard.yaml'));
});

test('the config page shows deploy/dashboard.yaml as it is', () => {
  assert.ok(blocks(docs('hub/config.md'), 'yaml').includes(body(read('deploy/dashboard.yaml'))), 'hub/config.md example differs from deploy/dashboard.yaml');
});

test('the Compose page shows deploy/compose.yaml as it is', () => {
  assert.ok(blocks(docs('hub/compose.md'), 'yaml').includes(body(read('deploy/compose.yaml'))), 'hub/compose.md differs from deploy/compose.yaml');
});

test('the deploy files use the image, port, volumes and user the Dockerfile sets', () => {
  const dockerfile = read('Dockerfile');
  assert.match(dockerfile, /PORT=8080/);
  assert.match(dockerfile, /DATA_DIR=\/data/);
  assert.match(dockerfile, /BACKUP_DIR=\/backups/);
  assert.match(dockerfile, /USER 1000:1000/);
  const compose = read('deploy/compose.yaml');
  assert.match(compose, /image: ghcr\.io\/ibrahimroshdy\/vesper:/);
  assert.match(compose, /"7900:8080"/);
  assert.match(compose, /vesper-data:\/data\n/);
  assert.match(compose, /vesper-backups:\/backups\n/);
  assert.match(compose, /\.\/dashboard\.yaml:\/config\/dashboard\.yaml:ro/);
  const k8s = read('deploy/kubernetes/vesper.yaml');
  assert.match(k8s, /image: ghcr\.io\/ibrahimroshdy\/vesper\n/);
  assert.match(k8s, /containerPort: 8080/);
  assert.match(k8s, /runAsUser: 1000/);
  assert.match(k8s, /mountPath: \/data \}/);
  assert.match(k8s, /mountPath: \/backups \}/);
  assert.match(k8s, /mountPath: \/config, readOnly: true/);
  assert.match(read('deploy/kubernetes/kustomization.yaml'), /name: ghcr\.io\/ibrahimroshdy\/vesper\n/);
});

test('no deploy file names a real address, or a real host but the documentation', () => {
  const files = [
    'deploy/compose.yaml',
    'deploy/.env.example',
    'deploy/dashboard.yaml',
    'deploy/kubernetes/vesper.yaml',
    'deploy/kubernetes/ingress.yaml',
    'deploy/kubernetes/kustomization.yaml',
  ];
  for (const f of files) {
    const t = read(f);
    for (const m of t.matchAll(/\b(\d{1,3})\.(\d{1,3})\.\d{1,3}\.\d{1,3}\b/g)) {
      assert.ok(['192.168.1.10', '127.0.0.1', '10.42.0.0', '172.16.0.0'].includes(m[0]), `${f}: ${m[0]} is not an example address`);
    }
    for (const m of t.matchAll(/\b[a-z0-9-]+(?:\.[a-z0-9-]+)*\.(?:com|dev|net|org|io|lan)\b/g)) {
      const ok = /(^|\.)example\.(com|lan)$/.test(m[0]) || ['ghcr.io', 'networking.k8s.io', 'cert-manager.io', 'kustomize.config.k8s.io', 'ibrahimroshdy.com'].includes(m[0]);
      assert.ok(ok, `${f}: ${m[0]} is not an example host`);
    }
  }
});
