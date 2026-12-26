// The shell: sign-in, then the navigation the Server reports for the principal and the
// screen the location names. Every screen is drawn from a payload of the Server; the
// client holds no class, field or port of any package (DSN-WSP-001).

import { lazy, Suspense, useCallback, useEffect, useState, type ReactNode } from "react";
import { Button } from "react-aria-components";
import { Api, ApiError } from "./api";
import { ApiContext } from "./context";
import { DECIDED, useLoad, useRoute } from "./hooks";
import type { NavClass, Session } from "./types";
import { SignIn } from "./screens/SignIn";

// the screens behind the sign-in are loaded when one is first shown
const DetailScreen = lazy(() => import("./screens/Detail").then((m) => ({ default: m.DetailScreen })));
const FormScreen = lazy(() => import("./screens/Form").then((m) => ({ default: m.FormScreen })));
const HistoryScreen = lazy(() => import("./screens/History").then((m) => ({ default: m.HistoryScreen })));
const InboxScreen = lazy(() => import("./screens/Inbox").then((m) => ({ default: m.InboxScreen })));
const ListScreen = lazy(() => import("./screens/List").then((m) => ({ default: m.ListScreen })));
const PortScreen = lazy(() => import("./screens/Port").then((m) => ({ default: m.PortScreen })));

export function App(): ReactNode {
  const [api, setApi] = useState<Api | null>(() => Api.restore());
  if (!api) return <SignIn onSignedIn={setApi} />;
  return (
    <ApiContext.Provider value={api}>
      <Shell api={api} onSignedOut={() => setApi(null)} />
    </ApiContext.Provider>
  );
}

function Screen({ route }: { route: string }): ReactNode {
  const [, kind, name, verb, port] = route.split("/").map(decodeURIComponent);
  if (kind === "c" && name) {
    return verb === "new" ? <FormScreen key={route} cls={name} /> : <ListScreen key={name} cls={name} />;
  }
  if (kind === "o" && name) {
    if (verb === "edit") return <FormScreen key={route} object={name} />;
    if (verb === "history") return <HistoryScreen key={route} object={name} />;
    if (verb === "do" && port) return <PortScreen key={route} object={name} port={port} />;
    return <DetailScreen key={name} object={name} />;
  }
  return <InboxScreen />;
}

function Shell({ api, onSignedOut }: { api: Api; onSignedOut: () => void }): ReactNode {
  const route = useRoute();
  const session = useLoad<Session>(() => api.session(), api.principal);
  const nav = useLoad<NavClass[]>(() => api.navigation(), api.principal);
  const [waiting, setWaiting] = useState(0);
  const count = useCallback(() => {
    api.inbox().then((i) => setWaiting(i.counts.approvals + i.counts.tasks), () => undefined);
  }, [api]);
  useEffect(count, [count, route]);
  useEffect(() => {
    window.addEventListener(DECIDED, count);
    return () => window.removeEventListener(DECIDED, count);
  }, [count]);

  const signOut = useCallback(() => {
    void api.signOut().then(onSignedOut);
  }, [api, onSignedOut]);
  // a session that ended on the Server: back to the sign-in
  const ended = [session.error, nav.error].some((e) => e instanceof ApiError && e.ended);
  useEffect(() => {
    if (ended) onSignedOut();
  }, [ended, onSignedOut]);

  const name = session.data?.principals?.[api.principal];
  const current = route.split("/")[1] === "c" ? decodeURIComponent(route.split("/")[2] ?? "") : "";
  const home = route === "/" || route.startsWith("/inbox");
  return (
    <div className="shell">
      <a className="skip" href="#main">Skip to the content</a>
      <header className="top">
        <span className="brand">UBOS</span>
        <span className="who">
          {name && <span>{name}</span>}
          {session.data?.role && <span className="hint">{(session.data.roles ?? [session.data.role]).join(", ")}</span>}
          <Button className="button quiet" onPress={signOut}>Sign out</Button>
        </span>
      </header>
      <nav className="nav" aria-label="Navigation">
        <ul>
          <li>
            <a href="#/inbox" aria-current={home ? "page" : undefined}>
              Inbox
              {waiting > 0 && <span className="count" aria-label={`${waiting} waiting`}>{waiting}</span>}
            </a>
          </li>
        </ul>
        {nav.data && nav.data.length > 0 && <h2 className="label">Records</h2>}
        <ul>
          {nav.data?.map((c) => (
            <li key={c.class}>
              <a href={`#/c/${encodeURIComponent(c.class)}`} aria-current={current === c.class ? "page" : undefined} title={c.description}>
                {c.label}
              </a>
            </li>
          ))}
        </ul>
        {nav.error && <p className="error" role="alert">{nav.error.message}</p>}
      </nav>
      <main id="main" className="main" tabIndex={-1}>
        <Suspense fallback={<p className="hint" role="status">Loading…</p>}>
          <Screen route={route} />
        </Suspense>
      </main>
    </div>
  );
}
