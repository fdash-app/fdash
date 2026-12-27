import {
  manifestProblems,
  missingCapabilities,
  PLUGIN_CAPABILITIES,
  type PluginManifest,
  parsePluginManifest,
  WITHDRAWN_PLUGIN_CAPABILITIES,
} from "@fdash-app/contracts";
import { apiRangeProblem } from "./api-range.ts";

type Checked = { readonly manifest: PluginManifest } | { readonly problem: string };

/** What an fdash of this plugin API offers (`offer` in the core's `plugin_adapters.rs`). */
const OFFERED = PLUGIN_CAPABILITIES.filter((name) => !(name in WITHDRAWN_PLUGIN_CAPABILITIES));

function capabilityProblems({ capabilities }: PluginManifest): readonly string[] {
  const missing = missingCapabilities({ capabilities: OFFERED }, capabilities);
  return missing.length === 0
    ? []
    : [`requires capabilities fdash does not offer: ${missing.map(withReplacement).join(", ")}`];
}

function withReplacement(name: string): string {
  const replacement = Object.entries(WITHDRAWN_PLUGIN_CAPABILITIES).find(([withdrawn]) => withdrawn === name);
  return replacement === undefined ? name : `${name} (use ${replacement[1]})`;
}

/** The manifest as fdash reads it, or what is wrong with it for fdash or for a plugin built with this SDK. */
export function checkedManifest(raw: unknown): Checked {
  const result = parsePluginManifest(raw);
  if (!result.success) {
    const issues = result.error.issues.map(
      (issue) => `${issue.path.join(".") || "(manifest)"}: ${issue.message}`,
    );
    return { problem: `The manifest is not valid:\n${issues.join("\n")}` };
  }
  const problems = [...manifestProblems(result.data), ...capabilityProblems(result.data)];
  if (problems.length > 0) return { problem: `The manifest is not valid:\n${problems.join("\n")}` };
  const range = apiRangeProblem(result.data.api);
  if (range !== undefined) return { problem: `The manifest does not fit this SDK:\n${range}` };
  return { manifest: result.data };
}

/** What is wrong with the content of a `manifest.json`, as the harness checks it; `undefined` when nothing is. */
export function manifestProblem(raw: unknown): string | undefined {
  const checked = checkedManifest(raw);
  return "problem" in checked ? checked.problem : undefined;
}
