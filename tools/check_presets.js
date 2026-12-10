const fs = require('fs');
const path = require('path');
globalThis.TextEncoder = TextEncoder;
require(path.join(__dirname, '..', 'bas-studio', 'studio', 'offline', 'editor', 'bas-core.js'));
const B = globalThis.StudioBAS;
const reportPath = process.argv[2] || path.join(__dirname, '..', 'var', 'preset-check.json');
const report = JSON.parse(fs.readFileSync(reportPath, 'utf8'));
let worst = { objects: 0, bytes: 0, durationMs: 0 };
const failures = [];
for (const [moduleId, action, status, bytes, script] of report.rows) {
  try {
    const stats = B.parse(script);
    const limits = B.limits(stats, 'modern');
    if (limits.length) throw new Error(limits.join('; '));
    worst.objects = Math.max(worst.objects, stats.count);
    worst.bytes = Math.max(worst.bytes, stats.bytes);
    worst.durationMs = Math.max(worst.durationMs, stats.durationMs);
  } catch (error) {
    failures.push(`${moduleId}/${action}: ${error.message}`);
  }
}
console.log(JSON.stringify({ actions: report.rows.length, worst, failures: failures.slice(0, 10) }, null, 2));
if (failures.length) process.exit(1);
