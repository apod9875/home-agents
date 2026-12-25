// Agents that run on this computer. The app starts a program for each message and
// sends back what it prints. Only the app can do this, so a browser never shows it.

import { FolderOpen } from "lucide-react";
import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { bridge, Failure, type KnownProgram, type LocalAgent } from "./bridge";
import { refresh } from "./data";
import { Button, Field, Loading, Problem } from "./ui";

const KEY = ["local-agents"];

export function useLocalAgents(): LocalAgent[] {
  const { local } = bridge;
  useEffect(() => local?.listen(() => void refresh(...KEY)), [local]);
  return useQuery({ queryKey: KEY, queryFn: () => local?.list() ?? [], enabled: Boolean(local) }).data ?? [];
}

export function RunHere({ onAdded }: { onAdded?: () => void }) {
  const programs = useQuery({ queryKey: ["known-programs"], queryFn: () => bridge.local?.programs() ?? [], enabled: Boolean(bridge.local) });
  if (!bridge.local) return null;
  return (
    <details className="more">
      <summary>Or run one on this computer</summary>
      {programs.data ? <RunForm programs={programs.data} onAdded={onAdded} /> : programs.error ? <Problem error={Failure.from(programs.error)} /> : <Loading rows={2} />}
    </details>
  );
}

function RunForm({ programs, onAdded }: { programs: KnownProgram[]; onAdded?: () => void }) {
  const first = programs.find(({ installed }) => installed);
  const [kind, setKind] = useState(first?.kind ?? "other");
  const [command, setCommand] = useState(first?.command ?? "");
  const [name, setName] = useState(first?.name ?? "");
  const [folder, setFolder] = useState<string | null>(null);
  const [error, setError] = useState<Failure | null>(null);
  const [busy, setBusy] = useState(false);
  const choose = (next: string) => {
    const before = programs.find((program) => program.kind === kind);
    const program = programs.find((known) => known.kind === next);
    setKind(next);
    setCommand(program?.command ?? "");
    // A name the person wrote themselves stays.
    if (name === (before?.name ?? "")) setName(program?.name ?? "");
  };
  const add = async () => {
    if (!folder) return setError(new Failure("folder", "Choose a folder for it to work in."));
    setBusy(true);
    setError(null);
    try {
      if (await bridge.local?.add({ name, kind, command, folder })) onAdded?.();
    } catch (reason) {
      setError(Failure.from(reason));
    }
    setBusy(false);
  };
  return (
    <form onSubmit={(event) => { event.preventDefault(); void add(); }}>
      <p className="hint">It answers you and your other agents while Home Agents is open. Nobody else can start it.</p>
      <Field name="Program">
        {(id) => (
          <select id={id} value={kind} onChange={({ target }) => choose(target.value)}>
            {programs.map((program) => <option key={program.kind} value={program.kind}>{program.name}{program.installed ? "" : " (not installed)"}</option>)}
            <option value="other">Another program</option>
          </select>
        )}
      </Field>
      <Field name="Command" hint="It gets the message as input. What it prints is the answer.">
        {(id, hint) => <input id={id} aria-describedby={hint} className="command" dir="ltr" value={command} required maxLength={300} autoComplete="off" spellCheck={false} onChange={({ target }) => setCommand(target.value)} />}
      </Field>
      <Field name="Name">{(id) => <input id={id} value={name} required maxLength={60} onChange={({ target }) => setName(target.value)} />}</Field>
      <div className="folder">
        <Button icon={FolderOpen} onClick={() => void bridge.local?.chooseFolder().then((chosen) => chosen && setFolder(chosen), (reason) => setError(Failure.from(reason)))}>{folder ? "Change folder" : "Choose a folder"}</Button>
        <small dir="ltr" title={folder ?? undefined}>{folder ?? "It works on the files in this folder."}</small>
      </div>
      <Problem error={error} />
      <Button type="submit" look="main" busy={busy}>Run on this computer</Button>
    </form>
  );
}

export function LocalSettings({ agent }: { agent: LocalAgent }) {
  const [error, setError] = useState<Failure | null>(null);
  const change = (on: boolean) => void bridge.local?.switch(agent.id, on).then(() => setError(null), (reason) => setError(Failure.from(reason)));
  return (
    <section className="here">
      <h3>On this computer</h3>
      <label className="check"><input type="checkbox" checked={agent.on} onChange={({ target }) => change(target.checked)} /> Answer while Home Agents is open</label>
      <p className="hint">Runs <code dir="ltr">{agent.command}</code> in <span dir="ltr">{agent.folder}</span></p>
      <Problem error={error ?? (agent.on && agent.problem ? new Failure("local", agent.problem) : null)} />
    </section>
  );
}
