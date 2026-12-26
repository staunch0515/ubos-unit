// The inbox: what waits for the principal — approvals and tasks — and what the principal
// asked for and is still open (DSN-WSP-112). An approval is decided here: approve,
// reject with a reason, or pass on to another person, chosen among those the Server
// reports as able to decide it.
//
// DEC-135: the rejection and the withdrawal of a pending change leave the object it is
// about as it is. Where the Server names the ports that refuse and take back the approval
// (`instead` of the subject, IF-NOD-073), Reject and Withdraw are those ports — the same
// as on the page of their object — and are not offered when the principal cannot call
// them. Reject and Withdraw end something for good, so each asks before it acts.

import { useState, type ReactNode } from "react";
import { Button, Input, Label, ListBox, ListBoxItem, Popover, Select, SelectValue, TextField } from "react-aria-components";
import { useApi } from "../context";
import { DECIDED, useLoad } from "../hooks";
import { instant, short, words } from "../format";
import type { Approval, Candidates, Inbox, Instead, Task, Values } from "../types";
import { valueText } from "../widgets/show";
import { StatusBadge } from "../widgets/status";
import { Failure, Fields, Loading, PageHead } from "./parts";

type Mode = "reject" | "reassign" | "withdraw" | null;

function ApprovalItem({ item, inbox, mine, onDone }: { item: Approval; inbox: Inbox; mine: boolean; onDone: (said: string) => void }): ReactNode {
  const api = useApi();
  const [mode, setMode] = useState<Mode>(null);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string>();
  const id = item.pending_change_id;
  const subject = item.subjects.find((s) => s.card) ?? item.subjects[0];
  const card = subject?.card;
  const what = subject?.port ? words(subject.port_label ?? subject.port) : "Change";
  const [people, setPeople] = useState<Candidates["items"]>();

  const passOn = () => {
    setText("");
    setError(undefined);
    setMode("reassign");
    setPeople(undefined);
    api.candidates(id).then((c) => setPeople(c.items), (e: Error) => {
      setMode(null);
      setError(e.message);
    });
  };

  const failed = (e: Error) => {
    setBusy(false);
    setError(e.message);
  };

  const decide = (action: "approve" | "reject" | "withdraw" | "reassign", said: string) => {
    setBusy(true);
    setError(undefined);
    const body: Values = action === "reject" ? { comment: text } : action === "reassign" ? { to: text.trim() } : {};
    api.decide(id, action, body).then(() => onDone(said), failed);
  };

  // DEC-135: the ports that stand for the rejection and the withdrawal, where the Server
  // names them. `undefined`: the pending change itself is rejected or withdrawn; `null`:
  // the action is a port the principal cannot call, so it is not offered.
  const instead = item.subjects.find((s) => s.instead)?.instead;
  const port = (action: "reject" | "withdraw"): Instead | null | undefined =>
    instead === undefined ? undefined : instead[action]?.available ? instead[action] : null;
  const rejectBy = port("reject");
  const withdrawBy = port("withdraw");
  const by = mode === "reject" ? rejectBy : mode === "withdraw" ? withdrawBy : undefined;

  const call = (p: Instead, said: string) => {
    setBusy(true);
    setError(undefined);
    api.execute(p.object_id, p.port, {}).then(() => onDone(said), failed);
  };

  const ask = (next: Mode) => {
    setText("");
    setError(undefined);
    setMode(next);
  };

  return (
    <li className="frame pad item" aria-labelledby={`pc-${id}`}>
      <div className="item-head">
        <h3 id={`pc-${id}`}>
          {card ? <>{what}: <a href={`#/o/${card.object_id}`}>{card.label} {short(card.title ?? "")}</a></> : what}
          {" "}<StatusBadge state={card?.state} />
        </h3>
        <p className="hint">
          {!mine && item.initiator && <>Requested by {valueText(item.initiator, inbox)} · </>}
          {item.requested_at && <time dateTime={item.requested_at}>{instant(item.requested_at)}</time>}
          {item.expires_at && <> · open until {instant(item.expires_at)}</>}
        </p>
      </div>
      {card && <Fields fields={card.fields} data={card.data} names={{ related: card.related, principals: inbox.principals }} />}
      {error && <p className="error" role="alert">{error}</p>}
      {mode === null ? (
        <div className="form-foot">
          {mine ? (
            withdrawBy === null ? null : withdrawBy?.params ? (
              <a className="button" href={`#/o/${withdrawBy.object_id}/do/${withdrawBy.port}`}>Withdraw</a>
            ) : (
              <Button className="button" isDisabled={busy} onPress={() => ask("withdraw")}>Withdraw</Button>
            )
          ) : (
            <>
              <Button className="button primary" isDisabled={busy} onPress={() => decide("approve", "Approved.")}>Approve</Button>
              {rejectBy === null ? null : rejectBy?.params ? (
                <a className="button" href={`#/o/${rejectBy.object_id}/do/${rejectBy.port}`}>Reject</a>
              ) : (
                <Button className="button" isDisabled={busy} onPress={() => ask("reject")}>Reject</Button>
              )}
              {item.reassignable && <Button className="button quiet" isDisabled={busy} onPress={passOn}>Reassign</Button>}
            </>
          )}
          {card && <a className="button quiet" href={`#/o/${card.object_id}/history`}>History</a>}
        </div>
      ) : (
        <div className="decide">
          {mode === "withdraw" ? (
            <p className="confirm" role="alert">
              {by
                ? <>Withdraw {by.title ? <strong>{by.title}</strong> : "it"}? This is its action {words(by.label)}; it cannot be undone.</>
                : <>Withdraw what you asked for? It will no longer wait for a decision; this cannot be undone.</>}
            </p>
          ) : mode === "reject" && by ? (
            <p className="confirm" role="alert">
              Reject {by.title ? <strong>{by.title}</strong> : "it"}? This is its action {words(by.label)}; it cannot be undone.
            </p>
          ) : mode === "reject" ? (
            <TextField className="field" value={text} onChange={setText} autoFocus isRequired validationBehavior="aria">
              <Label>Reason of the rejection</Label>
              <Input />
            </TextField>
          ) : people === undefined ? (
            <p className="hint" role="status">Loading…</p>
          ) : people.length === 0 ? (
            <p className="hint">Nobody else can decide this.</p>
          ) : (
            <Select
              className="field"
              selectedKey={text === "" ? null : text}
              onSelectionChange={(k) => setText(k === null ? "" : String(k))}
              placeholder="Choose a person"
              isRequired
              autoFocus
              validationBehavior="aria"
            >
              <Label>Pass on to</Label>
              <Button className="select">
                <SelectValue />
                <span aria-hidden="true">▾</span>
              </Button>
              <Popover className="popover">
                <ListBox>
                  {people.map((p) => (
                    <ListBoxItem key={p.principal} id={p.principal} textValue={p.name ?? short(p.principal)}>
                      {p.name ?? short(p.principal)}
                    </ListBoxItem>
                  ))}
                </ListBox>
              </Popover>
            </Select>
          )}
          <div className="form-foot">
            <Button
              className="button primary"
              isDisabled={busy || (by === undefined && mode !== "withdraw" && text.trim() === "")}
              onPress={() => {
                if (mode === "withdraw") {
                  if (by) call(by, "Withdrawn.");
                  else decide("withdraw", "Withdrawn.");
                } else if (mode === "reject") {
                  if (by) call(by, "Rejected.");
                  else decide("reject", "Rejected.");
                } else {
                  decide("reassign", "Passed on.");
                }
              }}
            >
              {mode === "withdraw" ? "Withdraw" : mode === "reject" ? "Reject" : "Reassign"}
            </Button>
            <Button className="button quiet" isDisabled={busy} onPress={() => setMode(null)}>{mode === "withdraw" || by ? "Back" : "Cancel"}</Button>
          </div>
        </div>
      )}
    </li>
  );
}

function TaskItem({ task, inbox, onDone }: { task: Task; inbox: Inbox; onDone: (said: string) => void }): ReactNode {
  const api = useApi();
  const [error, setError] = useState<string>();
  const own = task.owner === inbox.principal;
  const act = () => {
    api.task(own ? "release" : "claim", { task_id: task.task_id })
      .then(() => onDone(own ? "Released." : "Claimed."), (e: Error) => setError(e.message));
  };
  return (
    <li className="frame pad item">
      <div className="item-head">
        <h3>{task.title ?? words(task.task_type ?? "Task")} <StatusBadge state={task.state} /></h3>
        <p className="hint">
          {task.owner ? <>Owner: {valueText(task.owner, inbox)}</> : "Nobody owns it yet"}
          {task.due_at && <> · due {instant(task.due_at)}</>}
          {task.overdue && <> · <strong>overdue</strong></>}
        </p>
      </div>
      {error && <p className="error" role="alert">{error}</p>}
      <div className="form-foot">
        <Button className="button" onPress={act}>{own ? "Release" : "Claim"}</Button>
      </div>
    </li>
  );
}

export function InboxScreen(): ReactNode {
  const api = useApi();
  const inbox = useLoad<Inbox>(() => api.inbox(), "inbox");
  const [said, setSaid] = useState<string>();
  if (inbox.error) return <Failure error={inbox.error} />;
  const i = inbox.data;
  if (!i) return <Loading />;
  const done = (text: string) => {
    setSaid(text);
    inbox.reload();
    window.dispatchEvent(new Event(DECIDED));
  };
  const nothing = i.approvals.length === 0 && i.tasks.length === 0;
  return (
    <section aria-labelledby="inbox-title">
      <PageHead title={<span id="inbox-title">Inbox</span>} />
      {said && <p className="done" role="status">{said}</p>}
      {nothing && <p className="frame pad empty">Nothing waits for you.</p>}
      {i.approvals.length > 0 && (
        <>
          <h2 className="label">Waiting for your approval ({i.approvals.length})</h2>
          <ul className="items">
            {i.approvals.map((a) => <ApprovalItem key={a.pending_change_id} item={a} inbox={i} mine={false} onDone={done} />)}
          </ul>
        </>
      )}
      {i.tasks.length > 0 && (
        <>
          <h2 className="label">Tasks ({i.tasks.length})</h2>
          <ul className="items">
            {i.tasks.map((t) => <TaskItem key={t.task_id} task={t} inbox={i} onDone={done} />)}
          </ul>
        </>
      )}
      {i.requested.length > 0 && (
        <>
          <h2 className="label">Your requests that wait for a decision ({i.requested.length})</h2>
          <ul className="items">
            {i.requested.map((a) => <ApprovalItem key={a.pending_change_id} item={a} inbox={i} mine onDone={done} />)}
          </ul>
        </>
      )}
    </section>
  );
}
