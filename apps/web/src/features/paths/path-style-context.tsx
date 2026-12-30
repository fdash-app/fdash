import { type PathStyle, pathStyle, TEXT_FORM_STYLE } from "@fdash-app/web-core";
import { useQuery } from "@tanstack/react-query";
import { createContext, type ReactNode, useContext, useMemo } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { rootsQuery } from "../panel/roots-query.ts";

const PathStyleContext = createContext<PathStyle>(TEXT_FORM_STYLE);

/** Gives everything below the style the core writes its paths in. */
export function PathStyleProvider({ children }: { readonly children: ReactNode }) {
  const client = useCoreClient();
  const { data } = useQuery({ ...rootsQuery(client), select: (answer) => answer.windowsPaths });
  const style = useMemo(() => pathStyle(data), [data]);
  return <PathStyleContext value={style}>{children}</PathStyleContext>;
}

/** How this core's paths are shown to a person, edited and copied. */
export function usePathStyle(): PathStyle {
  return useContext(PathStyleContext);
}
