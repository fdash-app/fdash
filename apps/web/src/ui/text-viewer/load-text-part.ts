/** Not with `Suspense`, which holds what comes back 300 ms. */
export const loadPart = () => import("./text-part.ts");
export const loadEditPart = () => import("./text-edit-part.ts");
