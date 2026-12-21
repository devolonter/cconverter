import { readdir } from "node:fs/promises";
import { join, resolve } from "node:path";

type RunnerName = "go" | "bun" | "cargo";
export type App = { id: string; path: string; runner: RunnerName; services?: string[]; allowEmpty?: boolean };
type Lease = {
  env: Record<string, string>;
  verify?: (passed: Set<string>, output: string) => void;
  cleanup?: () => Promise<void>;
};
export type Adapter = {
  applies?(app: App): boolean;
  prepare(app: App): Promise<Lease>;
  reset?(app: App): Promise<void>;
};
type Report = {
  mode: "full" | "changed";
  status: "passed" | "failed" | "empty"; durationMs: number;
  passed: number; failed: number; skipped: number; diagnostics: string[];
};
type Runner = {
  canSelect?(app: App, signal: AbortSignal): Promise<boolean>;
  command(app: App, mode: Report["mode"], resources: Lease[]): string[];
  read(stdout: string, stderr: string, report: Report, env: Record<string, string>): { errors: string; passed?: Set<string> };
};
const root = resolve(import.meta.dir, "..");
const directory = join(import.meta.dir, "testing");
const valid = /^[a-z0-9][a-z0-9_-]*$/;

function diagnostic(message: string, env: Record<string, string>) {
  let text = message.replace(/\x1B\[[0-9;]*m/g, "").replace(/postgres(?:ql)?:\/\/\S+/gi, "[database]");
  for (const [name, value] of Object.entries({ ...process.env, ...env })) {
    if (value && /password|secret|token|database_url/i.test(name)) text = text.replaceAll(value, "***");
  }
  return text.trim().slice(-2000);
}

const runners: Record<RunnerName, Runner> = {
  go: {
    command(_app, _mode, resources) {
      return ["go", "test", "-json", "-run=.", "-skip=^$", ...(resources.length ? ["-count=1"] : []), "./..."];
    },
    read(stdout, _stderr, report, env) {
      let errors = "";
      const passed = new Set<string>();
      for (const line of stdout.split("\n")) {
        if (!line) continue;
        const event = JSON.parse(line);
        if (event.Test) {
          if (event.Action === "pass") {
            report.passed++;
            passed.add(event.Package + "/" + event.Test);
          }
          if (event.Action === "skip") report.skipped++;
          if (event.Action === "fail") {
            report.failed++;
            if (report.diagnostics.length < 5) report.diagnostics.push(diagnostic(event.Package + ": " + event.Test, env));
          }
        }
        if (event.Output && !/^(=== RUN|--- PASS|ok\s)/.test(event.Output)) errors += event.Output;
      }
      return { errors, passed };
    },
  },
  bun: {
    // Bun follows static imports. Configuration, dynamic providers and removals need full coverage.
    async canSelect(app, signal) {
      if (!Bun.which("git")) return false;
      const git = Bun.spawn(["git", "status", "--porcelain=v1", "--no-renames", "-zuall", "--", app.path], {
        cwd: root, signal, stdout: "pipe", stderr: "ignore",
      });
      const [code, output] = await Promise.all([git.exited, new Response(git.stdout).text()]);
      const prefix = join(app.path, "src") + "/";
      return code === 0 && output.split("\0").every(row => !row ||
        (/^[ AM?]{2} /.test(row) && row.slice(3).startsWith(prefix) && /\.[cm]?[jt]sx?$/.test(row)));
    },
    command(app, mode) {
      return [process.execPath, "test", "./src", "--no-color",
        ...(mode === "changed" ? ["--changed", "--pass-with-no-tests"] : app.allowEmpty ? ["--pass-with-no-tests"] : [])];
    },
    read(stdout, stderr, report) {
      const count = (label: string) => Number(stderr.match(new RegExp("^\\s*(\\d+) " + label + "\\b", "m"))?.[1] ?? 0);
      report.passed = count("pass");
      report.failed = count("fail");
      report.skipped = count("skip") + count("todo");
      return { errors: stdout };
    },
  },
  cargo: {
    command() {
      // Respect the selected package when the app is a workspace member.
      return ["cargo", "test", "--no-fail-fast", "--color", "never"];
    },
    read(stdout, _stderr, report) {
      for (const summary of stdout.matchAll(/^test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored;/gm)) {
        report.passed += Number(summary[1]);
        report.failed += Number(summary[2]);
        report.skipped += Number(summary[3]);
      }
      return { errors: stdout };
    },
  },
};

async function execute(app: App, env: Record<string, string>, resources: Lease[], report: Report, signal: AbortSignal) {
  const runner = runners[app.runner];
  const child = Bun.spawn(runner.command(app, report.mode, resources), {
    cwd: resolve(root, app.path), signal, stdout: "pipe", stderr: "pipe",
    env: { ...process.env, DATABASE_URL: undefined, TEST_DATABASE_URL: undefined, ...env },
  });
  const [code, stdout, stderr] = await Promise.all([
    child.exited, new Response(child.stdout).text(), new Response(child.stderr).text(),
  ]);
  const { errors, passed = new Set<string>() } = runner.read(stdout, stderr, report, env);
  if (code !== 0 || report.failed) throw Error((errors + stderr).trim() || "Test process exited with " + code);
  for (const resource of resources) resource.verify?.(passed, stdout);
  report.status = report.passed ? "passed" : "empty";
}

// Keep the same database lease until a full check has stopped its temporary API.
export function testSession(signal: AbortSignal) {
  const leases: Lease[] = [];
  const environments = new Map<string, Record<string, string>>();
  async function close() {
    const results = await Promise.allSettled(leases.splice(0).reverse().map(async lease => lease.cleanup?.()));
    if (results.some(r => r.status === "rejected")) throw Error("Test resource cleanup failed");
  }

  async function run(ids: string[] = [], reset = false, changed = false) {
    const start = Date.now();
    const apps: Record<string, Report> = Object.create(null);
    const files = await readdir(join(directory, "apps"), { withFileTypes: true });
    const names = files.filter(f => f.isFile() && f.name.endsWith(".json")).map(f => f.name.slice(0, -5)).sort();
    const selected = ids.length ? [...new Set(ids)] : names;
    if (!selected.length) throw Error("No test applications installed");
    const targets: App[] = [];
    for (const id of selected) {
      if (!valid.test(id) || !names.includes(id)) throw Error("Unknown app " + id + ". Available: " + names.join(", "));
      const config = await Bun.file(join(directory, "apps", id + ".json")).json();
      if (!Object.hasOwn(runners, config.runner) || !/^(?:\.|[\w-][\w.-]*(?:\/[\w-][\w.-]*)*)$/.test(config.path))
        throw Error("Invalid test configuration for " + id);
      targets.push({ ...config, id });
    }
    const adapters = new Map<string, Adapter>();
    for (const file of (await readdir(directory, { withFileTypes: true })).sort((a,b) => a.name.localeCompare(b.name))) {
      if (file.isFile() && /^[a-z][a-z0-9_-]*\.ts$/.test(file.name)) {
        adapters.set(file.name.slice(0, -3), (await import(join(directory, file.name))).default);
      }
    }
    for (const app of targets) {
      signal.throwIfAborted();
      const started = Date.now();
      const env: Record<string, string> = {};
      const report: Report = apps[app.id] = { mode: "full", status: "passed", durationMs: 0, passed: 0, failed: 0, skipped: 0, diagnostics: [] };
      try {
        const resources: Lease[] = [];
        for (const service of app.services ?? []) {
          if (!adapters.has(service)) throw Error("Missing test adapter: " + service);
        }
        for (const [name, adapter] of adapters) {
          if (!app.services?.includes(name) && !adapter.applies?.(app)) continue;
          if (reset) { await adapter.reset?.(app); continue; }
          const lease = await adapter.prepare(app);
          leases.push(lease);
          resources.push(lease);
          for (const key of Object.keys(lease.env)) {
            if (Object.hasOwn(env, key)) throw Error("Duplicate test setting: " + key);
          }
          Object.assign(env, lease.env);
        }
        if (!reset) {
          environments.set(resolve(root, app.path), env);
          if (changed && await runners[app.runner].canSelect?.(app, signal)) report.mode = "changed";
          await execute(app, env, resources, report, signal);
        }
      } catch (error) {
        report.status = "failed";
        report.diagnostics = [...report.diagnostics.slice(0, 5), diagnostic(String(error), env)];
      }
      report.durationMs = Date.now() - started;
    }
    const status = Object.values(apps).some(r => r.status === "failed") ? "failed" : "passed";
    return { status, durationMs: Date.now() - start, apps, diagnostics: [] };
  }
  return { run, environments, close };
}

if (import.meta.main) {
  const controller = new AbortController();
  for (const event of ["SIGINT", "SIGTERM"] as const) process.on(event, () => controller.abort());
  const session = testSession(controller.signal);
  try {
    const args = process.argv.slice(2);
    const reset = args.length === 1 && args[0] === "--reset";
    const changed = args[0] === "--changed";
    const result = await session.run(reset ? [] : changed ? args.slice(1) : args, reset, changed);
    await session.close();
    console.log(JSON.stringify(result));
    if (result.status === "failed") process.exitCode = 1;
  } catch (error) {
    console.log(JSON.stringify({ status: "failed", durationMs: 0, apps: {}, diagnostics: [diagnostic(String(error), {})] }));
    process.exitCode = 1;
  } finally { await session.close(); }
}
