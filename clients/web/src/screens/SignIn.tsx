// Sign-in: a username and a password (and the code of an authenticator when the account
// has one) against the identity API of the Server. The answer is a bearer token; the
// client keeps it for the tab and sends it with every request. No cookie is set.

import { useState, type FormEvent, type ReactNode } from "react";
import { Button, Form, Input, Label, TextField } from "react-aria-components";
import { Api, ApiError } from "../api";

export function SignIn({ onSignedIn }: { onSignedIn: (api: Api) => void }): ReactNode {
  const [username, setUsername] = useState("");
  const [password, setPassword] = useState("");
  const [totp, setTotp] = useState("");
  const [needsCode, setNeedsCode] = useState(false);
  const [error, setError] = useState<string>();
  const [busy, setBusy] = useState(false);
  // a Server of several organisations is told which one by the address (?tenant=…)
  const tenant = new URLSearchParams(window.location.search).get("tenant") ?? undefined;

  const submit = (e: FormEvent) => {
    e.preventDefault();
    setBusy(true);
    setError(undefined);
    Api.signIn(username.trim(), password, totp.trim() || undefined, tenant).then(onSignedIn, (err: unknown) => {
      setBusy(false);
      if (err instanceof ApiError && err.code === "IAM.STEP_UP_REQUIRED") {
        setNeedsCode(true);
        setError("Enter the code of your authenticator.");
      } else {
        setError(err instanceof Error ? err.message : "The sign-in failed.");
      }
    });
  };

  return (
    <main className="signin">
      <Form className="card" onSubmit={submit} aria-labelledby="signin-title">
        <h1 id="signin-title">Sign in</h1>
        <TextField className="field" name="username" value={username} onChange={setUsername} isRequired autoFocus validationBehavior="aria">
          <Label>Username</Label>
          <Input autoComplete="username" autoCapitalize="none" spellCheck={false} />
        </TextField>
        <TextField className="field" name="password" type="password" value={password} onChange={setPassword} isRequired validationBehavior="aria">
          <Label>Password</Label>
          <Input autoComplete="current-password" />
        </TextField>
        {needsCode && (
          <TextField className="field" name="totp" value={totp} onChange={setTotp} validationBehavior="aria">
            <Label>Authenticator code</Label>
            <Input autoComplete="one-time-code" inputMode="numeric" />
          </TextField>
        )}
        {error && <p className="error" role="alert">{error}</p>}
        <Button className="button primary" type="submit" isDisabled={busy || !username || !password}>
          {busy ? "Signing in…" : "Sign in"}
        </Button>
      </Form>
    </main>
  );
}
