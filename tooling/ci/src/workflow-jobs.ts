/** The text of each job of a workflow, by its id. */
export const workflowJobs = (workflow: string): ReadonlyMap<string, string> =>
  new Map(
    workflow
      .slice(workflow.indexOf("\njobs:\n") + "\njobs:\n".length)
      .split(/^(?= {2}[a-z0-9-]+:$)/m)
      .flatMap((block) => {
        const id = /^ {2}([a-z0-9-]+):$/m.exec(block)?.[1];
        return id === undefined ? [] : [[id, block] as const];
      }),
  );
