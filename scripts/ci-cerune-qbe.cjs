// Run after cargo test, using the Cerune sources Cargo has already checked out.
const { execFileSync } = require('child_process');
const { createHash } = require('crypto');
const fs = require('fs');
const path = require('path');

const host = /^host: (.+)$/m.exec(execFileSync('rustc', ['-vV'], { encoding: 'utf8' }))[1];
const { packages } = JSON.parse(execFileSync('cargo', [
    'metadata', '--locked', '--offline', '--format-version', '1', '--filter-platform', host,
], { maxBuffer: 64 * 1024 * 1024 }));
const cerune = packages.filter(pkg => pkg.name === 'cerune-lang');
if (cerune.length !== 1) throw new Error('expected one locked cerune-lang package');
const root = path.dirname(cerune[0].manifest_path);
const archive = fs.readFileSync(path.join(root, '.github/vendor/qbe/qbe-1.3.tar.xz'));
const digest = createHash('sha256').update(archive).digest('hex');
if (digest !== 'd587905d620dc5e1d2bfa7c2cc642b9b837aa89a3188c6e37b53d756cf66e320') {
    throw new Error('QBE 1.3 SHA-256 mismatch');
}
console.log('QBE 1.3', digest, 'from', cerune[0].source);
fs.mkdirSync('target/whitebase-ci', { recursive: true });
execFileSync('tar', ['-xJf', '-', '-C', 'target/whitebase-ci'], { input: archive });
