# Trial of a production deployment

Tools for a **trial** of a fresh single-node deployment in the `production` preset: the
installation, both Buks, a small organisation and a walk through the browser, at the
operator's terminal. A trial is **not** acceptance evidence (the acceptance kits are
`verify/acceptance/ph3/` and `verify/acceptance/ph4/`); it shows that a host works before
people use it. The first trial, its findings and the Chinese checklist are in
`docs/reports/trial-deploy-zh.md` and `docs/reports/deploy-checklist-zh.md`.

| File | What |
|---|---|
| `../../../crates/ubos-node/packaging/install-ubos.sh` | INSTALL.md sections 2 to 7 as one command on a fresh, dedicated Ubuntu host; `--check-only` checks the host and changes nothing |
| `trial_setup.py` | the administrator's password, the second administrator, demo people, `leave` 2.0 and `rooms` 1.0 by change sets of two administrators, the organisation, the rooms, then the walk |
| `walk_trial.mjs` | the walk: sign-in, a leave request approved by the manager, a room booking, with screenshots; on the page helpers of `verify/scenarios/web/lib.mjs` |
| `reset_password.py` | an administrator sets new passwords (printable ASCII only) for `checker`, `admin` or a demo person |

```
sudo crates/ubos-node/packaging/install-ubos.sh --check-only --domain ubos.example.com
sudo crates/ubos-node/packaging/install-ubos.sh --package ubos-server-<v>-x86_64-linux.tar.gz --sums SHA256SUMS \
     --domain ubos.example.com --certbot ops@example.com
npm install --prefix ~/ubos-trial playwright && npx --prefix ~/ubos-trial playwright install --with-deps chromium
sudo python3 verify/acceptance/trial/trial_setup.py --url https://ubos.example.com
sudo python3 verify/acceptance/ph3/run_host.py --out ~/ubos-trial/reports verify-install
```

**Secrets.** Every password is typed hidden and never written, printed or passed on a
command line; the walk receives the people through a pipe. The state directory
(`~/ubos-trial`, outside the checkout) keeps user names, DIDs, the log, the result of the
walk and the screenshots. Type passwords with an English (ASCII) input source: the tools
refuse other characters, because an input method can type full-width symbols in a terminal
that a browser never types (finding T-3 of the report).

**Behind a reverse proxy.** When the Server is reached through a proxy on port 443 (the
port of the Server not open at the firewall), pass `--url https://<name>:<port>` to
`run_host.py` on the host itself to check the Server rather than the proxy; through the
proxy the check "plain HTTP gets no HTTP answer" fails by construction (finding T-5).
