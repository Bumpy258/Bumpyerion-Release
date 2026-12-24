// Runs every test page; fails if any prints FAIL, crashes, or checks nothing.
const { spawnSync } = require("child_process"), fs = require("fs");
let bad = 0;
for (const f of fs.readdirSync(__dirname).filter((f) => f.endsWith(".js") && !["run.js", "parts.js"].includes(f))) {
  const r = spawnSync(process.execPath, [f], { cwd: __dirname, encoding: "utf8", timeout: 60000 });
  const out = r.stdout + r.stderr, ok = r.status === 0 && /^ok|ALL PASS/m.test(out) && !/^(FAIL|not ok)/m.test(out);
  console.log(ok ? "pass" : "FAIL", f);
  if (!ok) { bad++; console.log(out.split("\n").filter((l) => !/^ok/.test(l)).slice(0, 15).join("\n")); }
}
process.exit(bad ? 1 : 0);
