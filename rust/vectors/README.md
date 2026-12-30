# Test vectors

One JSON list per line: a schema or function, its input, and what the TypeScript code answered. Tests of the Rust crates
replay them.

**Generated** from `packages/contracts` by `pnpm gen:rust-contracts`: `contracts/`, `contract-functions.jsonl`,
`json.jsonl`, `manifest-problems.jsonl` and `shared-values.jsonl`. `pnpm check` fails while they are stale. Change the contract, never the file.

**Fixed**, listed with checksums in `fixed.sha256`: `domain/`, `name-filter.json` and
`../crates/adapters/tests/server/node_state.snap`. They say what the Node core answered, before it left the repository
(`docs/progress/remove-node-core.md`). Nothing can make them again, and they are never made from the Rust core: that would
test the code against itself.

**Written by people**: `rendition-names.json`, the files whose thumbnail may be asked for, with the declarations of plugins
that decide it. The core (`crates/application/tests/use_cases/rendition_names.rs`) and `mayHaveRendition` of `web-core`
(`tooling/architecture/src/rendition-names.test.ts`) answer the same.

`path-styles.json` says how a core on Windows writes paths. People write it. The core
(`crates/core-api/src/wire/path_dto.rs`), which also reads each text back, and the web app
(`tooling/architecture/src/path-style-vectors.test.ts`) answer the same.

`text-search.json` says where a text is found, with letters whose case is no simple matter (Czech, German, Turkish, Greek). People write it. The core
(`crates/job-runtime/src/text_scan/found_text.rs`) and the search of a text in memory in the browser
(`apps/web/src/infrastructure/text-logic/own-text-source.test.ts`) answer the same.

`text-edit.json` says which steps come of inputs into a file and which bytes it has then, both in hexadecimal digits. People write it. The crate
`shared/text-edit` and its module in the web app (`apps/web/src/infrastructure/text-logic/text-logic.process.test.ts`) answer the same.

## Where the fixed files come from

- `domain/`: `packages/domain` at commit `f62fd08c` of the branch `backup/dev-before-final-squash` ("test: take the lists and limits the domain shares from the
  contracts"), by `tooling/rust-codegen/src/vectors/domain/` of that commit with `pnpm gen:rust-contracts`. Each function has 96
  random inputs or a multiple of it (`many` in the `*-calls.ts` files), and chosen ones at the edges of its rules
  (`edge-calls.ts`). The seed of the random ones is the first argument of `many`, for example `"validate"`, so that
  commit makes the same files on every machine.
- `name-filter.json`: `packages/domain/src/name-filter.vectors.ts` at the same commit. It is the specification of the name
  filter for the core and for the filter module of `web-core`, whose copy is compared with it
  (`tooling/architecture/src/name-filter-vectors.test.ts`).
- `node_state.snap`: what `packages/adapters-node/src/stored-state.test.ts` stored at the same commit.

The domain has no rule of hidden names any more: the `hidden` key of the answers about names in `domain/names.jsonl` is
that of the former rule, the dot, which the replay puts in itself to compare the other keys.

## When a rule changes on purpose

1. Give the new rule an example test (`rust/crates/domain/tests/examples/`).
2. Remove exactly the lines that contradict it. Do not edit their answers. In `name-filter.json` a changed or new line is
   right, because people write that list; change the copy in `web-core` with it. A changed stored format replaces
   `node_state.snap` as a whole.
3. In this folder run `sha256sum -b <file>` and put the new checksum in `fixed.sha256`.
4. Name the rule, and how many lines went, in the commit message.
