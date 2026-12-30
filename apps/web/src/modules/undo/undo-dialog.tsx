import type { JobDto, UndoPreviewDto } from "@fdash-app/contracts";
import { Button, Checkbox, FieldGroup, FormError, LongList, Modal } from "@fdash-app/ui-kit";
import { jobUndoKind } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useMemo, useState } from "react";
import { jobLabelTexts } from "../../features/jobs/job-label-text.ts";
import { usePathStyle } from "../../features/paths/path-style-context.tsx";
import type { ShownUndo, UndoDialogActions } from "./undo-dialog-state.ts";
import { reasonText, stepText } from "./undo-texts.ts";

export interface UndoDialogProps {
  readonly t: TFunction;
  readonly shown: ShownUndo;
  readonly jobs: readonly JobDto[];
  readonly actions: UndoDialogActions;
}

/**
 * What an undo would do, before it does anything (ADR-0055): the steps with a checkbox each, and everything that stays
 * as it is, with the reason. The focus starts on Cancel, so no key press starts an undo that nobody has read. The
 * dialog stays while the core answers and when it refuses, with the reason.
 */
export function UndoDialog({ t, shown, jobs, actions }: UndoDialogProps) {
  const { job, passed, step } = shown;
  const paths = usePathStyle();
  const [excluded, setExcluded] = useState<ReadonlySet<number>>(new Set());
  // Taking back an undo does the job again.
  const kind = jobUndoKind(job, jobs) === "undo" ? "redo" : "undo";
  const title = t(`undo.title.${kind}`, { label: jobLabelTexts(t, paths, job.label).long });
  const plan = step.kind === "preview" ? step.preview.plan : undefined;
  const total = plan?.operations.length ?? 0;
  const chosen = total - excluded.size;
  const sending = step.kind === "preview" && step.sending;
  const toggle = (index: number, checked: boolean) =>
    setExcluded((current) => {
      const next = new Set(current);
      if (checked) next.delete(index);
      else next.add(index);
      return next;
    });
  const start = () => {
    if (!sending) actions.confirm([...excluded].sort((a, b) => a - b));
  };
  return (
    <Modal
      title={title}
      onClose={() => actions.close()}
      actions={
        <>
          <Button data-autofocus onClick={() => actions.close()}>
            {t(plan === undefined && step.kind !== "looking" ? "undo.close" : "undo.cancel")}
          </Button>
          {plan === undefined ? null : (
            <Button
              variant="primary"
              disabled={chosen === 0}
              // Not `disabled`: the button keeps the focus for another try.
              aria-disabled={sending}
              onClick={start}
            >
              {t(`undo.confirm.${kind}`, { count: chosen })}
            </Button>
          )}
        </>
      }
    >
      {passed === undefined ? null : (
        <p className="m-0">{t("undo.passed", { label: jobLabelTexts(t, paths, passed.label).long })}</p>
      )}
      {step.kind === "looking" ? (
        <p role="status" className="m-0">
          {t("undo.looking")}
        </p>
      ) : step.kind === "refused" ? (
        <FormError>{step.reason}</FormError>
      ) : (
        <>
          <UndoSteps t={t} preview={step.preview} excluded={excluded} onToggle={toggle} disabled={sending} />
          <LeftAsIs t={t} preview={step.preview} />
          {chosen < total || step.refusal !== null ? (
            // In view however far the steps are scrolled.
            <div className="sticky -bottom-1 grid gap-1 bg-surface py-1">
              {chosen < total ? (
                <p role="status" className="m-0 text-muted-fg">
                  {t("undo.chosen", { chosen, total })}
                </p>
              ) : null}
              {step.refusal === null ? null : <FormError>{step.refusal}</FormError>}
            </div>
          ) : null}
        </>
      )}
    </Modal>
  );
}

interface UndoStepsProps {
  readonly t: TFunction;
  readonly preview: UndoPreviewDto;
  readonly excluded: ReadonlySet<number>;
  readonly onToggle: (index: number, checked: boolean) => void;
  readonly disabled: boolean;
}

/** How many items go back and how many stay, then the steps. */
function UndoSteps({ t, preview, excluded, onToggle, disabled }: UndoStepsProps) {
  const paths = usePathStyle();
  const { plan, leftOutCount } = preview;
  const lostOthers = useMemo(() => new Set(preview.lostOthers), [preview]);
  const operations = plan?.operations ?? [];
  const back = operations.length === 0 ? t("undo.nothing") : t("undo.back", { count: operations.length });
  return (
    <>
      <p className="m-0">
        {leftOutCount === 0 ? back : `${back} ${t("undo.stay", { count: leftOutCount })}`}
      </p>
      {operations.some((operation) => operation.type === "delete") ? (
        <p className="m-0 text-muted-fg">{t("undo.onlyIfUnchanged")}</p>
      ) : null}
      {preview.stoppedEarly === true ? <p className="m-0">{t("undo.stoppedEarly")}</p> : null}
      {operations.length === 0 ? null : (
        <LongList
          label={t("undo.list")}
          count={operations.length}
          renderItem={(index) => {
            const operation = operations[index];
            return operation === undefined ? null : (
              <Checkbox
                label={stepText(t, paths, operation)}
                {...(lostOthers.has(index) ? { description: t("undo.lostOther") } : {})}
                checked={!excluded.has(index)}
                disabled={disabled}
                onCheckedChange={(checked) => onToggle(index, checked)}
              />
            );
          }}
        />
      )}
    </>
  );
}

/** What stays as it is, each with the reason; the core names the first ones and counts them all. */
function LeftAsIs({ t, preview }: { readonly t: TFunction; readonly preview: UndoPreviewDto }) {
  const paths = usePathStyle();
  const { leftOut, leftOutCount } = preview;
  if (leftOutCount === 0) return null;
  const label = t("undo.stayList", { count: leftOutCount });
  const more = leftOutCount - leftOut.length;
  return (
    <FieldGroup label={label}>
      <LongList
        label={label}
        count={leftOut.length}
        renderItem={(index) => {
          const item = leftOut[index];
          return item === undefined ? null : (
            <p className="m-0 grid py-1">
              <span>{paths.text(item.path)}</span>
              <span className="text-meta text-muted-fg">{reasonText(t, item.reason)}</span>
            </p>
          );
        }}
      />
      {more > 0 ? <p className="m-0 text-muted-fg">{t("undo.more", { count: more })}</p> : null}
    </FieldGroup>
  );
}
