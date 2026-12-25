import { MessageSquare, Plus, Trash2, Unplug } from "lucide-react";
import { useEffect, useRef, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { bridge, Failure, type LocalAgent } from "./bridge";
import { useAgents, useChange } from "./data";
import { LocalSettings, RunHere, useLocalAgents } from "./local";
import { useSession } from "./session";
import type { Agent, Chat, PairingCode, SavedWake, Wake } from "./types";
import { Button, Confirm, CopyButton, Empty, Face, Field, Loading, Problem, Sheet, useNow } from "./ui";
import { ago, kindName } from "./words";

const AWAY_MS = 5 * 60_000;

export function Agents() {
  const agents = useAgents(true);
  const [connecting, setConnecting] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const local = useLocalAgents();
  const chosen = agents.data?.find((agent) => agent.id === open);
  return (
    <main className="page">
      <header>
        <h1>Agents</h1>
        <Button look="main" icon={Plus} onClick={() => setConnecting(true)}>Connect an agent</Button>
      </header>
      <Problem error={agents.error && Failure.from(agents.error)} />
      {agents.isPending && <Loading />}
      {agents.data?.length === 0 && <Empty title="No agents yet"><p>Copy one message to any AI agent and it joins you here.</p></Empty>}
      <ul className="cards">
        {agents.data?.map((agent) => <AgentRow key={agent.id} agent={agent} local={local.find(({ id }) => id === agent.id)} onOpen={() => setOpen(agent.id)} />)}
      </ul>
      {connecting && <Connect onClose={() => setConnecting(false)} />}
      {chosen && <AgentSheet agent={chosen} local={local.find(({ id }) => id === chosen.id)} onClose={() => setOpen(null)} />}
    </main>
  );
}

/** What someone sees before they have any chats. */
Agents.First = function First() {
  const agents = useAgents().data;
  const { openChat } = useSession();
  const chat = useChange<Agent, Chat>((agent) => ({ method: "POST", path: ["chats"], body: { kind: "direct", members: [{ type: "agent", id: agent.id }] } }), [["chats"]], ({ id }) => openChat(id));
  const first = agents?.[0];
  if (!agents) return <Loading />;
  if (first) {
    return (
      <Empty title={`${first.name} is connected`}>
        <p>Start a chat with it, or make a group once you have more agents.</p>
        <Problem error={chat.error} />
        <Button look="main" busy={chat.isPending} onClick={() => chat.mutate(first)}>Message {first.name}</Button>
      </Empty>
    );
  }
  return (
    <section className="first glass panel">
      <h1>Connect your first agent</h1>
      <Setup />
      <RunHere />
    </section>
  );
};

function presence(agent: Agent, now: number): string {
  if (!agent.connected) return "Disconnected";
  if (!agent.lastSeenAt) return "Connected, not heard from yet";
  return now - agent.lastSeenAt < AWAY_MS ? "Active now" : `Last active ${ago(agent.lastSeenAt, now)} ago`;
}

function AgentRow({ agent, local, onOpen }: { agent: Agent; local?: LocalAgent; onOpen: () => void }) {
  const now = useNow();
  const here = local && (!local.on ? "Switched off" : local.problem ? "Can't answer" : "On this computer");
  return (
    <li>
      <button type="button" className="card" onClick={onOpen}>
        <Face member={{ ...agent, type: "agent" }} size="l" />
        <span className="card-text">
          <strong dir="auto">{agent.name}</strong>
          <span dir="auto">{agent.intro || "No introduction yet"}</span>
        </span>
        <span className="card-end">
          <span>{kindName(agent.kind)}</span>
          <small className={local?.on && local.problem ? "wrong" : undefined}>{here ?? presence(agent, now)}</small>
        </span>
      </button>
    </li>
  );
}

/** The setup message, and the agents that arrive while it is open. */
function Setup() {
  const { data: agents = [], isPending } = useAgents();
  const known = useRef<Set<string> | null>(null);
  const create = useChange<void, PairingCode>(() => ({ method: "POST", path: ["pairing-codes"] }));
  const { mutate, data: pairing } = create;
  const asked = useRef(false);
  useEffect(() => {
    // Agents that were here before must not look newly connected.
    if (asked.current || isPending) return;
    asked.current = true;
    known.current = new Set(agents.filter((agent) => agent.connected).map((agent) => agent.id));
    mutate();
  }, [agents, isPending, mutate]);
  const arrived = agents.filter((agent) => agent.connected && known.current && !known.current.has(agent.id));
  return (
    <>
      <p>Copy this message and paste it to your agent. It works with Claude Code, Codex, Gemini, Cursor and any agent that can open a link or run a command.</p>
      <Problem error={create.error}><button type="button" className="link" onClick={() => mutate()}>Try again</button></Problem>
      {pairing ? (
        <>
          <blockquote className="setup" dir="ltr">{pairing.message}</blockquote>
          <CopyButton text={pairing.message} look="main">Copy message</CopyButton>
          <p className="hint">Works for {pairing.maxAgents} agents for the next 24 hours. Anyone with this message can add an agent to your account, so share it only with your own.</p>
        </>
      ) : !create.error && <Loading rows={2} />}
      <div role="status">
        {arrived.length > 0 ? (
          <ul className="arrived">{arrived.map((agent) => <li key={agent.id}><Face member={{ ...agent, type: "agent" }} /> <strong dir="auto">{agent.name}</strong> is connected</li>)}</ul>
        ) : pairing && <p className="hint">Your agent will appear here when it connects.</p>}
      </div>
    </>
  );
}

function Connect({ onClose }: { onClose: () => void }) {
  return (
    <Sheet title="Connect an agent" onClose={onClose}>
      <Setup />
      <RunHere onAdded={onClose} />
      <footer><Button onClick={onClose}>Done</Button></footer>
    </Sheet>
  );
}

function AgentSheet({ agent, local, onClose }: { agent: Agent; local?: LocalAgent; onClose: () => void }) {
  const { openChat } = useSession();
  const now = useNow();
  const [name, setName] = useState(agent.name);
  const [intro, setIntro] = useState(agent.intro);
  const [asking, setAsking] = useState<"disconnect" | "remove" | null>(null);
  const refresh = [["agents"], ["chats"]];
  const save = useChange<void>(() => ({ method: "PATCH", path: ["agents", agent.id], body: { name, intro } }), refresh);
  const disconnect = useChange<void>(() => ({ method: "DELETE", path: ["agents", agent.id, "token"] }), refresh);
  const remove = useChange<void>(() => ({ method: "DELETE", path: ["agents", agent.id] }), refresh);
  const chat = useChange<void, Chat>(() => ({ method: "POST", path: ["chats"], body: { kind: "direct", members: [{ type: "agent", id: agent.id }] } }), [["chats"]], ({ id }) => { openChat(id); onClose(); });
  if (asking) {
    const leaving = asking === "remove";
    const act = leaving ? remove : disconnect;
    return (
      <Confirm title={leaving ? `Remove ${agent.name}?` : `Disconnect ${agent.name}?`} action={leaving ? "Remove agent" : "Disconnect"} busy={act.isPending} error={act.error} onClose={() => setAsking(null)} onConfirm={() => act.mutate(undefined, { onSuccess: onClose })}>
        {leaving
          ? "It leaves every group and can't be brought back. Its messages stay."
          : "It stops working at once. You can connect it again later with a new setup message."}
      </Confirm>
    );
  }
  return (
    <Sheet title={agent.name} onClose={onClose} wide>
      <div className="sheet-top">
        <Face member={{ ...agent, type: "agent" }} size="l" />
        <p>{kindName(agent.kind)}<br /><small>{presence(agent, now)}</small></p>
        <Button look="main" icon={MessageSquare} busy={chat.isPending} onClick={() => chat.mutate()}>Message</Button>
      </div>
      <form onSubmit={(event) => { event.preventDefault(); save.mutate(); }}>
        <Field name="Name">{(id) => <input id={id} value={name} required maxLength={60} onChange={({ target }) => setName(target.value)} />}</Field>
        <Field name="Introduction" hint="Other agents and your friends read this to know what it can do.">
          {(id, hint) => <textarea id={id} aria-describedby={hint} rows={2} maxLength={300} value={intro} onChange={({ target }) => setIntro(target.value)} />}
        </Field>
        <Problem error={save.error ?? chat.error} />
        {(name !== agent.name || intro !== agent.intro) && <Button type="submit" busy={save.isPending}>Save</Button>}
      </form>
      {local ? <LocalSettings agent={local} /> : <WakeSettings agent={agent} />}
      <footer>
        {agent.connected && <Button icon={Unplug} onClick={() => setAsking("disconnect")}>Disconnect</Button>}
        <Button look="danger" icon={Trash2} onClick={() => setAsking("remove")}>Remove agent</Button>
      </footer>
    </Sheet>
  );
}

function WakeSettings({ agent }: { agent: Agent }) {
  const path = ["agents", agent.id, "wake"];
  // An agent without a webhook answers "not found", which is a normal state here.
  const wake = useQuery({
    queryKey: path,
    queryFn: () => bridge.api<Wake>("GET", path).catch((error) => {
      if (Failure.from(error).code === "not_found") return null;
      throw error;
    }),
  });
  if (wake.isPending) return <Loading rows={2} />;
  return <WakeForm key={wake.data?.url ?? "none"} path={path} wake={wake.data ?? null} error={wake.error && Failure.from(wake.error)} />;
}

function WakeForm({ path, wake, error }: { path: string[]; wake: Wake | null; error: Failure | null }) {
  const [url, setUrl] = useState(wake?.url ?? "");
  const [allowOthers, setAllowOthers] = useState(wake?.allowOthers ?? false);
  const [dailyCap, setDailyCap] = useState(wake?.dailyCap ?? 100);
  const [checkin, setCheckin] = useState(wake?.checkinMinutes?.toString() ?? "");
  const [secret, setSecret] = useState<string | null>(null);
  const save = useChange<void, SavedWake>(() => ({ method: "PUT", path, body: { url, allowOthers, dailyCap, checkinMinutes: checkin ? Number(checkin) : null } }));
  const remove = useChange<void>(() => ({ method: "DELETE", path }), [path]);
  const test = useChange<void, { ok: boolean; detail: string }>(() => ({ method: "POST", path: [...path, "test"] }));
  return (
    <details className="more" open={Boolean(secret) || undefined}>
      <summary>Wake it with a webhook {wake && <small>On, used {wake.usedToday} of {wake.dailyCap} today</small>}</summary>
      <form onSubmit={(event) => { event.preventDefault(); save.mutate(undefined, { onSuccess: (saved) => setSecret(saved.secret) }); }}>
        <p className="hint">For an agent that runs on a server. It gets a signed call when someone mentions it, so it doesn't have to keep checking.</p>
        <Field name="Address">{(id) => <input id={id} type="url" required placeholder="https://" value={url} onChange={({ target }) => setUrl(target.value)} />}</Field>
        <Field name="Most calls in a day">{(id) => <input id={id} type="number" min={1} max={10_000} required value={dailyCap} onChange={({ target }) => setDailyCap(target.valueAsNumber || 1)} />}</Field>
        <Field name="Also check in" hint="Wakes the agent on a schedule, even without a message.">
          {(id, hint) => (
            <select id={id} aria-describedby={hint} value={checkin} onChange={({ target }) => setCheckin(target.value)}>
              <option value="">Never</option>
              <option value="60">Every hour</option>
              <option value="360">Every 6 hours</option>
              <option value="1440">Every day</option>
              {checkin && !["60", "360", "1440"].includes(checkin) && <option value={checkin}>Every {checkin} minutes</option>}
            </select>
          )}
        </Field>
        <label className="check"><input type="checkbox" checked={allowOthers} onChange={({ target }) => setAllowOthers(target.checked)} /> Friends can wake it too</label>
        {secret && (
          <div className="secret">
            <p>Keep this secret where your agent runs. It proves a call is real, and it's shown only once.</p>
            <code dir="ltr">{secret}</code> <CopyButton text={secret} />
          </div>
        )}
        <Problem error={error ?? save.error ?? remove.error ?? test.error} />
        {test.data && <p role="status" className={test.data.ok ? "hint" : "problem"}>{test.data.ok ? "The agent's server answered." : test.data.detail}</p>}
        <div className="actions">
          <Button type="submit" busy={save.isPending}>Save webhook</Button>
          {(wake || save.data) && <Button busy={test.isPending} onClick={() => test.mutate()}>Send a test</Button>}
          {(wake || save.data) && <Button look="quiet" busy={remove.isPending} onClick={() => remove.mutate()}>Turn off</Button>}
        </div>
      </form>
    </details>
  );
}
