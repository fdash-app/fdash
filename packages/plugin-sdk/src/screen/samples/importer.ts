import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

type Step = "source" | "check" | "import";

/** A flow in steps. Where it is, what was typed and the running task survive a restart of the plugin and of fdash. */
export const importer = screen(async ({ kv, savedState, runTask, startTask, followTask, close }) => {
  const { step, address, job } = savedState({
    step: state<Step>("source"),
    address: state(""),
    job: state(""),
  });
  const loadFound = () => kv.get<string[]>(`found/${address.get()}`, []);
  let found = await loadFound();
  let importing = job.get() === "" ? undefined : followTask(job.get(), "Importing");

  async function look() {
    await runTask("import.look", { address: address.get() }, "Looking at the source");
    found = await loadFound();
    step.set("check");
  }

  async function bring() {
    importing = await startTask("import.bring", { address: address.get() }, "Importing");
    job.set(importing.jobId);
    step.set("import");
  }

  const views = {
    source: () => [
      ui.textField("Address").bind(address),
      ui.button("Next", look, { style: "primary", disabled: address.get() === "" }),
    ],
    check: () => [
      ui.text(`${found.length} albums were found.`),
      ui.button("Back", () => {
        step.set("source");
      }),
      ui.button("Import", bring, { style: "primary", disabled: found.length === 0 }),
    ],
    import: () => [
      importing && ui.progress(importing),
      importing?.status === "succeeded" && ui.text("All albums are here."),
      // One that fdash does not know any more may have ended well: look first, before anything is imported twice.
      importing?.status === "unknown" && ui.button("Look again", look),
      (importing?.status === "failed" || importing?.status === "cancelled") && ui.button("Try again", bring),
      ui.button("Close", close, { style: "primary", disabled: importing?.isRunning }),
    ],
  };
  return () => [ui.header([ui.title("Importer")]), ...ui.step(step.get(), views[step.get()]())];
});
