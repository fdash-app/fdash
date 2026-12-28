import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import ts from "typescript";
import { describe, expect, it } from "vitest";

/**
 * The examples of the plugin guide that stand for themselves compile against the SDK as it is: those that export something, and
 * whole screens, whose imports the guide leaves out.
 * The others use names that the text around them explains.
 */
const guide = readFileSync(new URL("../../../docs/plugins.md", import.meta.url), "utf8");

const IMPORTS = 'import { screen, ui } from "@fdash-app/plugin-sdk/screen";\nexport ';

const examplesIn = (markdown: string) =>
  [...markdown.matchAll(/^```ts\n([\s\S]*?)^```$/gm)]
    .map(([, code = ""]) => (/^const \w+ = screen\(/.test(code) ? IMPORTS + code : code))
    .filter(
      (code) => /^import .*"@fdash-app\/plugin-sdk\/(server|screen)"/m.test(code) && /^export /m.test(code),
    );

/** "Cannot find name": a whole screen may call functions that the text around it explains. */
const UNKNOWN_NAME = 2304;

/** What the compiler says of the examples, each as a module of this package. */
function problemsOf(examples: readonly string[]): string[] {
  const modules = new Map(
    examples.map((code, at) => [
      fileURLToPath(new URL(`example-${at}.ts`, import.meta.url)).replaceAll("\\", "/"),
      code,
    ]),
  );
  const options: ts.CompilerOptions = {
    strict: true,
    noEmit: true,
    skipLibCheck: true,
    exactOptionalPropertyTypes: true,
    allowImportingTsExtensions: true,
    target: ts.ScriptTarget.ESNext,
    module: ts.ModuleKind.NodeNext,
    moduleResolution: ts.ModuleResolutionKind.NodeNext,
    customConditions: ["@fdash-app/source"],
    lib: ["lib.esnext.d.ts"],
    types: [],
  };
  const host = ts.createCompilerHost(options);
  const { fileExists, readFile, getSourceFile } = host;
  host.fileExists = (file) => modules.has(file) || fileExists(file);
  host.readFile = (file) => modules.get(file) ?? readFile(file);
  host.getSourceFile = (file, version, ...rest) => {
    const code = modules.get(file);
    return code === undefined
      ? getSourceFile(file, version, ...rest)
      : ts.createSourceFile(file, code, version, true);
  };
  const program = ts.createProgram([...modules.keys()], options, host);
  return [...modules.keys()].flatMap((file) => {
    const source = program.getSourceFile(file);
    return [...program.getSyntacticDiagnostics(source), ...program.getSemanticDiagnostics(source)]
      .filter(({ code }) => code !== UNKNOWN_NAME)
      .map(({ messageText }) => ts.flattenDiagnosticMessageText(messageText, "\n"));
  });
}

describe("the examples of the plugin guide", () => {
  it("compile against the SDK", () => {
    const examples = examplesIn(guide);
    expect(examples.length).toBeGreaterThanOrEqual(4);
    expect(problemsOf(examples)).toEqual([]);
  });

  it("fail with an element that is gone", () => {
    const old =
      'import { screen, ui } from "@fdash-app/plugin-sdk/screen";\nexport const old = screen(() => () => [ui.split([])]);\n';
    expect(problemsOf([old]).join()).toContain("'split' does not exist");
  });
});
