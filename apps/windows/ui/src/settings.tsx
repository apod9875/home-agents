import { useQuery } from "@tanstack/react-query";
import { type ReactNode, useEffect, useState } from "react";
import { bridge, Failure, type Opened } from "./bridge";
import { useApiKeys, useChange, useDevices } from "./data";
import { useSession } from "./session";
import type { Account, ApiKey, CreatedApiKey, Device } from "./types";
import { Button, Confirm, CopyButton, Field, Loading, Problem, useNow } from "./ui";
import { ago, day, time } from "./words";

const SCOPES = [
  { scope: "chats:read", name: "Read chats" },
  { scope: "chats:write", name: "Send messages and change chats" },
  { scope: "agents:read", name: "See your agents" },
  { scope: "agents:write", name: "Connect and change agents" },
];

export function Settings() {
  const { opened, reopen, update } = useSession();
  // Another device may have changed the account. A recovery key never goes away, so an answer
  // from before it was made must not hide it. Without an answer, what is known stays.
  useEffect(() => {
    bridge.api<{ account: Account }>("GET", ["me"]).then(
      ({ account }) => update({ name: account.name, ...(account.hasRecoveryKey && { hasRecoveryKey: true }) }),
      () => {},
    );
  }, [update]);
  return (
    <main className="page settings">
      <header><h1>Settings</h1></header>
      <Name />
      <Devices />
      <Recovery />
      <Part title="Use another account on this device" about="Enter a code from a device that already has the account, or its recovery key. The chats on this device now will no longer be shown here.">
        <ReturnForm onOpened={reopen} />
      </Part>
      <Keys />
      <Part title="Server" about={`This device uses ${opened.server}.`}><ServerForm onOpened={reopen} /></Part>
      <Startup />
    </main>
  );
}

function Part({ title, about, children }: { title: string; about?: string; children: ReactNode }) {
  return (
    <section>
      <h2>{title}</h2>
      {about && <p>{about}</p>}
      {children}
    </section>
  );
}

function Name() {
  const { opened, reopen } = useSession();
  const [typed, setName] = useState<string | null>(null);
  const name = typed ?? opened.account.name;
  const save = useChange<void, Account>(() => ({ method: "PATCH", path: ["me"], body: { name } }));
  return (
    <Part title="Your name" about="Your friends and agents see this name.">
      <form className="inline" onSubmit={(event) => { event.preventDefault(); save.mutate(undefined, { onSuccess: (account) => { setName(null); reopen({ ...opened, account }); } }); }}>
        <Field name="Name">{(id) => <input id={id} value={name} required maxLength={60} onChange={({ target }) => setName(target.value)} />}</Field>
        <Button type="submit" disabled={name.trim() === opened.account.name} busy={save.isPending}>Save</Button>
      </form>
      <Problem error={save.error} />
    </Part>
  );
}

function Devices() {
  const devices = useDevices();
  const now = useNow();
  const [removing, setRemoving] = useState<Device | null>(null);
  const link = useChange<void, { code: string; expiresAt: number }>(() => ({ method: "POST", path: ["devices", "link-codes"] }));
  const remove = useChange<string>((id) => ({ method: "DELETE", path: ["devices", id] }), [["devices"]]);
  return (
    <Part title="Devices" about="Use the same account on your phone or another computer.">
      <Problem error={(devices.error && Failure.from(devices.error)) ?? link.error} />
      {devices.isPending && <Loading rows={2} />}
      <ul className="lines">
        {devices.data?.map((device) => (
          <li key={device.id}>
            <span>{device.name} <small>{device.current ? "This device" : device.lastSeenAt ? `Used ${ago(device.lastSeenAt, now)} ago` : `Added ${day(device.createdAt)}`}</small></span>
            {!device.current && <Button look="quiet" onClick={() => setRemoving(device)}>Remove</Button>}
          </li>
        ))}
      </ul>
      {link.data ? (
        <div className="secret">
          <p>Enter this code in Settings on the other device before {time(link.data.expiresAt)}.</p>
          <code dir="ltr">{link.data.code}</code> <CopyButton text={link.data.code} />
        </div>
      ) : <Button busy={link.isPending} onClick={() => link.mutate()}>Add a device</Button>}
      {removing && (
        <Confirm title={`Remove ${removing.name}?`} action="Remove device" busy={remove.isPending} error={remove.error} onClose={() => setRemoving(null)} onConfirm={() => remove.mutate(removing.id, { onSuccess: () => setRemoving(null) })}>
          It loses access to your chats at once.
        </Confirm>
      )}
    </Part>
  );
}

function Recovery() {
  const { opened, update } = useSession();
  const [replacing, setReplacing] = useState(false);
  const create = useChange<void, { recoveryKey: string }>(() => ({ method: "POST", path: ["me", "recovery-key"] }), [], () => {
    setReplacing(false);
    // From now on, another key would cancel this one, so it has to ask first.
    update({ hasRecoveryKey: true });
  });
  const has = opened.account.hasRecoveryKey;
  return (
    <Part title="Recovery key" about="If you lose every device, this key is the only way back to your account. Keep it somewhere safe, away from this computer.">
      {create.data ? (
        <div className="secret">
          <p>Write it down now. It's shown only once.</p>
          <code dir="ltr">{create.data.recoveryKey}</code> <CopyButton text={create.data.recoveryKey} />
        </div>
      ) : (
        <Button busy={create.isPending} onClick={() => (has ? setReplacing(true) : create.mutate())}>{has ? "Replace the recovery key" : "Create a recovery key"}</Button>
      )}
      {has && !create.data && <p className="hint">You already have one. A new key stops the old one from working.</p>}
      {!replacing && <Problem error={create.error} />}
      {replacing && (
        <Confirm title="Replace the recovery key?" action="Replace key" busy={create.isPending} error={create.error} onClose={() => setReplacing(false)} onConfirm={() => create.mutate()}>
          The key you saved before stops working at once. You'll need to save the new one.
        </Confirm>
      )}
    </Part>
  );
}

function Keys() {
  const keys = useApiKeys();
  const now = useNow();
  const [name, setName] = useState("");
  const [scopes, setScopes] = useState(["chats:read"]);
  const create = useChange<void, CreatedApiKey>(() => ({ method: "POST", path: ["api-keys"], body: { name, scopes } }), [["api-keys"]]);
  const [revoking, setRevoking] = useState<ApiKey | null>(null);
  const revoke = useChange<string>((id) => ({ method: "DELETE", path: ["api-keys", id] }), [["api-keys"]]);
  return (
    <Part title="API keys" about="For your own scripts. Agents don't need one, because they connect with the setup message.">
      <ul className="lines">
        {keys.data?.map((key) => (
          <li key={key.id}>
            <span><span dir="auto">{key.name}</span> <small>{key.lastUsedAt ? `Used ${ago(key.lastUsedAt, now)} ago` : "Never used"}, {SCOPES.filter(({ scope }) => key.scopes.includes(scope)).map((scope) => scope.name.toLowerCase()).join(", ")}</small></span>
            <Button look="quiet" onClick={() => setRevoking(key)}>Revoke</Button>
          </li>
        ))}
      </ul>
      {create.data && (
        <div className="secret">
          <p>Copy the key for “{create.data.key.name}” now. It's shown only once.</p>
          <code dir="ltr">{create.data.secret}</code> <CopyButton text={create.data.secret} />
        </div>
      )}
      <form onSubmit={(event) => { event.preventDefault(); create.mutate(undefined, { onSuccess: () => setName("") }); }}>
        <Field name="New key">{(id) => <input id={id} value={name} required maxLength={60} placeholder="What it's for" onChange={({ target }) => setName(target.value)} />}</Field>
        <fieldset className="checks">
          <legend>It may</legend>
          {SCOPES.map(({ scope, name: label }) => (
            <label key={scope} className="check">
              <input type="checkbox" checked={scopes.includes(scope)} onChange={({ target }) => setScopes(target.checked ? [...scopes, scope] : scopes.filter((known) => known !== scope))} /> {label}
            </label>
          ))}
        </fieldset>
        <Problem error={(keys.error && Failure.from(keys.error)) ?? create.error} />
        <Button type="submit" disabled={scopes.length === 0} busy={create.isPending}>Create key</Button>
      </form>
      {revoking && (
        <Confirm title={`Revoke “${revoking.name}”?`} action="Revoke key" busy={revoke.isPending} error={revoke.error} onClose={() => setRevoking(null)} onConfirm={() => revoke.mutate(revoking.id, { onSuccess: () => setRevoking(null) })}>
          Every script that uses this key stops working at once. It can't be brought back.
        </Confirm>
      )}
    </Part>
  );
}

function Startup() {
  const start = useQuery({ queryKey: ["starts-at-login"], queryFn: () => bridge.startsAtLogin() });
  const [error, setError] = useState<Failure | null>(null);
  const change = (on: boolean) => bridge.startAtLogin(on).then(() => start.refetch(), (reason) => setError(Failure.from(reason)));
  return (
    <Part title="Startup" about="Closing the window keeps Home Agents running next to the clock, so messages still reach you.">
      <label className="check"><input type="checkbox" checked={start.data ?? false} onChange={({ target }) => void change(target.checked)} /> Start Home Agents when I turn on this computer</label>
      <Problem error={error} />
    </Part>
  );
}

function useOpening(onOpened: (opened: Opened) => void) {
  const [error, setError] = useState<Failure | null>(null);
  const [busy, setBusy] = useState(false);
  const run = (opening: Promise<Opened>) => {
    setBusy(true);
    setError(null);
    opening.then(onOpened, (reason) => setError(Failure.from(reason))).finally(() => setBusy(false));
  };
  return { error, busy, run };
}

/** A link code is short and a recovery key is long, so one box takes both. */
export function ReturnForm({ onOpened }: { onOpened: (opened: Opened) => void }) {
  const [text, setText] = useState("");
  const { error, busy, run } = useOpening(onOpened);
  const code = text.trim();
  return (
    <form onSubmit={(event) => { event.preventDefault(); run(code.startsWith("har_") ? bridge.recover(code) : bridge.link(code)); }}>
      <Field name="Device code or recovery key">{(id) => <input id={id} value={text} required autoComplete="off" dir="ltr" onChange={({ target }) => setText(target.value)} />}</Field>
      <Problem error={error} />
      <Button type="submit" busy={busy}>Open that account</Button>
    </form>
  );
}

export function ServerForm({ onOpened }: { onOpened: (opened: Opened) => void }) {
  const [address, setAddress] = useState("");
  const { error, busy, run } = useOpening(onOpened);
  const open = /^http:\/\/(?!localhost\b|127\.|\[::1\])/.test(address.trim());
  return (
    <form className="inline" onSubmit={(event) => { event.preventDefault(); run(bridge.useServer(address)); }}>
      <Field name="Another server" hint={open ? "This address isn't encrypted. Others on the same network could read your messages." : undefined}>
        {(id, hint) => <input id={id} type="url" aria-describedby={hint} value={address} required placeholder="https://" onChange={({ target }) => setAddress(target.value)} />}
      </Field>
      <Button type="submit" busy={busy}>Use it</Button>
      <Problem error={error} />
    </form>
  );
}
