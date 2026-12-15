// Fails when a tracked file holds something that must not be public:
// a GUID, a SharePoint or onmicrosoft host, or an email address.
// Usage: node tools/scan-private.mjs [--self-test] [file...]
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const RULES = [
  ["guid", /\b[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\b/gi],
  ["sharepoint host", /\b[a-z0-9-]+\.sharepoint\.com\b/gi],
  ["onmicrosoft host", /\b[a-z0-9-]+\.onmicrosoft\.com\b/gi],
  ["email", /\b[\w.+-]+@[\w-]+(\.[\w-]+)+\b/g],
];
// Placeholders that are safe to publish.
const ALLOWED = [
  /^0{8}-/,
  /^2a527703-1f6f-4559-a332-d8a7d288cd88$/, // Microsoft's SharePoint app for Teams, same in every tenant
  /contoso\.sharepoint\.com$/i, /@odata\.type$/i, /@example\.(com|org)$/i, /@users\.noreply\.github\.com$/i];

export function scan(text) {
  const hits = [];
  text.split("\n").forEach((line, i) => {
    for (const [kind, re] of RULES) {
      for (const m of line.matchAll(re)) {
        if (!ALLOWED.some((ok) => ok.test(m[0]))) hits.push({ line: i + 1, kind });
      }
    }
  });
  return hits;
}

function selfTest() {
  // Built at runtime so this file itself stays clean.
  const guid = ["1a2b3c4d", "aaaa", "bbbb", "cccc", "1a2b3c4d5e6f"].join("-");
  const bad = [guid, "acme" + ".sharepoint.com", "acme" + ".onmicrosoft.com", "a.b" + "@" + "acme.co.jp"];
  const good = ["0".repeat(8) + guid.slice(8), "contoso" + ".sharepoint.com", "a" + "@" + "example.com", "*.sharepoint.com"];
  for (const s of bad) if (scan(s).length !== 1) throw new Error("missed: " + s);
  for (const s of good) if (scan(s).length !== 0) throw new Error("false hit: " + s);
  console.log("scan-private self-test ok");
}

const args = process.argv.slice(2);
if (args[0] === "--self-test") {
  selfTest();
} else {
  const files = args.length ? args : execFileSync("git", ["ls-files", "-z"], { encoding: "utf8" }).split("\0").filter(Boolean);
  let bad = 0;
  for (const f of files) {
    if (/\.(lock|png|ico|webp)$/.test(f)) continue;
    for (const h of scan(readFileSync(f, "utf8"))) {
      console.error(`${f}:${h.line}: ${h.kind}`);
      bad++;
    }
  }
  if (bad) process.exit(1);
  console.log(`scan-private: ${files.length} files clean`);
}
