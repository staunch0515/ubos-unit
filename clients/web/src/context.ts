import { createContext, useContext } from "react";
import type { Api } from "./api";

/** The session of the signed-in principal. */
export const ApiContext = createContext<Api | null>(null);

/** The session inside the shell: every screen has one. */
export function useApi(): Api {
  const api = useContext(ApiContext);
  if (!api) throw new Error("no session");
  return api;
}
