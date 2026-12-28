import { Icon, IconButton } from "@fdash-app/ui-kit";
import { commandTitle, HEADER_COMMANDS } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { useViewersView } from "../features/viewers/viewers-context.ts";

/** The buttons of fdash in the header of a tab. */
export function HeaderTools({ tabId }: { readonly tabId: string }) {
  const { t } = useTranslation();
  const { run, commandOn } = useViewersView();
  return HEADER_COMMANDS.map((id) => {
    const command = commandOn(tabId, id);
    if (command?.icon === undefined) return null;
    return (
      <IconButton
        key={id}
        label={commandTitle(t, command, id)}
        variant="ghost"
        onClick={() => run(tabId, id)}
      >
        <Icon name={command.icon} />
      </IconButton>
    );
  });
}
