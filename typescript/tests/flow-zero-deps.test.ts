import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, expect, it } from "vitest";

const FLOW_SRC_DIR = resolve(import.meta.dirname, "../src/flow");
const FORBIDDEN_IMPORT_PREFIXES = [
  "@connectrpc/",
  "@bufbuild/",
  "node:",
  "../transport",
  "../auth",
  "../client",
  "../errors",
  "../generated",
];

function extractImportSpecifiers(source: string): string[] {
  const specs: string[] = [];
  const staticImportRe = /(?:import|export)\s+(?:type\s+)?[\s\S]*?\s+from\s+["']([^"']+)["']/g;
  const dynamicImportRe = /import\(\s*["']([^"']+)["']\s*\)/g;
  for (const re of [staticImportRe, dynamicImportRe]) {
    let m: RegExpExecArray | null;
    while ((m = re.exec(source)) !== null) {
      if (m[1]) {
        specs.push(m[1]);
      }
    }
  }
  return specs;
}

describe("@enactr/sdk/flow zero-network boundary", () => {
  it("contains zero network, Connect, Protobuf, or Node.js runtime imports", async () => {
    const files = readdirSync(FLOW_SRC_DIR).filter((f) => f.endsWith(".ts"));
    expect(files.length).toBeGreaterThan(0);

    for (const file of files) {
      const content = readFileSync(resolve(FLOW_SRC_DIR, file), "utf8");
      const specifiers = extractImportSpecifiers(content);
      for (const spec of specifiers) {
        for (const forbidden of FORBIDDEN_IMPORT_PREFIXES) {
          expect(
            spec.startsWith(forbidden) || spec.includes("/generated/"),
            `${file} imports forbidden module "${spec}"`,
          ).toBe(false);
        }
      }
    }

    // Dynamic import works cleanly with no network/fetch dependency
    const flowModule = await import("../src/flow/index.js");
    const yaml = flowModule.actionsToYaml([flowModule.commandAction({ command: "echo zero-net" })]);
    expect(yaml).toContain("echo zero-net");
  });
});
