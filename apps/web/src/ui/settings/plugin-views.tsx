import type { PluginDto } from "@fdash-app/contracts";
import { Button, FormError, SettingSection } from "@fdash-app/ui-kit";
import { useQuery } from "@tanstack/react-query";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import { useCoreClient } from "../../features/core-client-context.tsx";
import { errorText } from "../../features/errors/error-text.ts";

/**
 * What the screens of a plugin remember of how the user likes them (ADR-0060): not a setting, so only that there is something, and the
 * way back to how the plugin made them. Nothing is shown for a plugin without it.
 */
export function PluginViews({ plugin }: { readonly plugin: Pick<PluginDto, "id"> }) {
  const { t } = useTranslation();
  const client = useCoreClient();
  const params = { id: plugin.id };
  const { data: count = 0 } = useQuery({
    queryKey: ["remembered-screens", plugin.id],
    queryFn: async () => {
      const listed = await client.listRemembered({ params });
      return listed.ok ? listed.value.items.length : 0;
    },
    // A screen may have been changed since the page was open last.
    staleTime: 0,
  });
  const [reset, setReset] = useState<"asked" | "done" | { readonly problem: string }>();
  if (count === 0) return null;
  const forget = async () => {
    setReset("asked");
    const forgotten = await client.forgetRemembered({ params });
    setReset(forgotten.ok ? "done" : { problem: errorText(t, forgotten.error) });
  };
  return (
    <SettingSection title={t("plugins.views.title")}>
      <div className="flex flex-wrap items-start gap-x-4 gap-y-2 py-2">
        <p className="m-0 shrink-0 grow basis-32 text-sm text-muted-fg" role="status">
          {t(reset === "done" ? "plugins.views.done" : "plugins.views.help")}
        </p>
        <Button disabled={reset === "asked" || reset === "done"} onClick={() => void forget()}>
          {t("plugins.views.reset")}
        </Button>
      </div>
      {typeof reset === "object" ? <FormError>{reset.problem}</FormError> : null}
    </SettingSection>
  );
}
