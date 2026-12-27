import { createContext, useContext } from "react";
import type { Api } from "./api";
import type { Candidates } from "./types";

/** The session of the signed-in principal. */
export const ApiContext = createContext<Api | null>(null);

/** The session inside the shell: every screen has one. */
export function useApi(): Api {
  const api = useContext(ApiContext);
  if (!api) throw new Error("no session");
  return api;
}

/** What a form gives the widgets of its fields: the people a field that picks a person
 *  can name, asked of the Server by the name of the field. Absent: the form has none. */
export interface FormSources {
  people?: (field: string) => Promise<Candidates["items"]>;
}

export const FormContext = createContext<FormSources>({});
