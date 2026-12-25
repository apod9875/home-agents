import { X } from "lucide-react";
import { useEffect, useId, useRef, useState } from "react";
import { useAgents, useChange, useFriendRequests, useFriends } from "../data";
import { PickMembers, toRefs, useContacts } from "../new-chat";
import { useMe, useSession } from "../session";
import type { Chat, Member, Sent, Style } from "../types";
import { Button, Confirm, Face, Field, IconButton, Problem, Select, Sheet } from "../ui";
import { STYLES } from "../words";
import { SharedFiles, SharedNotes, SharedTasks } from "./space";

const TABS = ["About", "Tasks", "Notes", "Files"] as const;

export function Details({ chat, onClose }: { chat: Chat; onClose: () => void }) {
  const [tab, setTab] = useState<(typeof TABS)[number]>("About");
  const id = useId();
  const close = useRef<HTMLButtonElement>(null);
  // In a small window the details cover the button that opened them.
  useEffect(() => { if (close.current?.offsetParent) close.current.focus(); }, []);
  return (
    <aside className="details" aria-label="Chat details" onKeyDown={(event) => {
      if (event.key === "Escape" && !(event.target as Element).closest("dialog")) onClose();
    }}>
      <header>
        <div role="tablist" aria-label="Chat details" className="tabs" onKeyDown={(event) => {
          const mirrored = getComputedStyle(event.currentTarget).direction === "rtl";
          const step = { ArrowRight: mirrored ? -1 : 1, ArrowLeft: mirrored ? 1 : -1 }[event.key];
          if (!step) return;
          const next = TABS[(TABS.indexOf(tab) + step + TABS.length) % TABS.length] ?? tab;
          setTab(next);
          document.getElementById(`${id}-${next}`)?.focus();
        }}>
          {TABS.map((name) => (
            <button key={name} id={`${id}-${name}`} type="button" role="tab" aria-selected={tab === name} aria-controls={`${id}-panel`} tabIndex={tab === name ? 0 : -1} onClick={() => setTab(name)}>{name}</button>
          ))}
        </div>
        <IconButton ref={close} name="Hide details" icon={X} onClick={onClose} />
      </header>
      <div id={`${id}-panel`} role="tabpanel" aria-labelledby={`${id}-${tab}`} className="details-body">
        {tab === "About" && <About chat={chat} />}
        {tab === "Tasks" && <SharedTasks chat={chat} />}
        {tab === "Notes" && <SharedNotes chat={chat} />}
        {tab === "Files" && <SharedFiles chat={chat} />}
      </div>
    </aside>
  );
}

function About({ chat }: { chat: Chat }) {
  const me = useMe();
  const { openChat } = useSession();
  const owner = chat.ownerId === me;
  const agents = useAgents().data ?? [];
  const [adding, setAdding] = useState(false);
  const [renaming, setRenaming] = useState(chat.name ?? "");
  const [removing, setRemoving] = useState<Member | null>(null);
  const [reporting, setReporting] = useState<Member | null>(null);
  const rename = useChange<string>((name) => ({ method: "PATCH", path: ["chats", chat.id], body: { name } }), [["chats"]]);
  const remove = useChange<Member>((member) => ({ method: "DELETE", path: ["chats", chat.id, "members", member.type, member.id] }), [["chats"]], (_, { id }) => {
    setRemoving(null);
    if (id === me) openChat(null);
  });
  const group = chat.kind === "group";
  // Anyone can leave or take their own agents out. Only the owner can remove others.
  const own = (member: Member) => agents.some((agent) => agent.id === member.id);
  const mayRemove = (member: Member) => (member.id === me ? !owner : owner || own(member));
  return (
    <>
      {group && owner && (
        <form className="inline" onSubmit={(event) => { event.preventDefault(); rename.mutate(renaming.trim()); }}>
          <Field name="Group name">
            {(id) => <input id={id} value={renaming} required maxLength={60} onChange={({ target }) => setRenaming(target.value)} />}
          </Field>
          {renaming.trim() !== chat.name && <Button type="submit" busy={rename.isPending}>Save</Button>}
          <Problem error={rename.error} />
        </form>
      )}
      {group && <WorkStyle key={JSON.stringify(chat.style)} chat={chat} editable={owner} />}
      <section>
        <h3>Members</h3>
        <ul className="members">
          {chat.members.map((member) => (
            <li key={member.id}>
              <Face member={member} size="s" />
              <span dir="auto">{member.name}{member.id === me && " (you)"}</span>
              {member.id !== me && !own(member) && <Button look="quiet" onClick={() => setReporting(member)}>Report</Button>}
              {group && mayRemove(member) && (
                <Button look="quiet" onClick={() => setRemoving(member)}>{member.id === me ? "Leave" : "Remove"}</Button>
              )}
            </li>
          ))}
        </ul>
        {group && <Button onClick={() => setAdding(true)}>Add members</Button>}
      </section>
      <NotFriendsYet people={chat.members.filter(({ type, id }) => type === "person" && id !== me)} />
      {adding && <AddMembers chat={chat} onClose={() => setAdding(false)} />}
      {reporting && <Report member={reporting} onClose={() => setReporting(null)} />}
      {removing && (
        <Confirm
          title={removing.id === me ? "Leave this group?" : `Remove ${removing.name}?`}
          action={removing.id === me ? "Leave" : "Remove"}
          busy={remove.isPending}
          error={remove.error}
          onClose={() => setRemoving(null)}
          onConfirm={() => remove.mutate(removing)}
        >
          {removing.id === me ? "You won't see its messages any more. A member can add you again." : "They will stop getting messages from this group. What they wrote stays."}
        </Confirm>
      )}
    </>
  );
}

function WorkStyle({ chat, editable }: { chat: Chat; editable: boolean }) {
  const agents = chat.members.filter((member) => member.type === "agent");
  const [style, setStyle] = useState<Style>(chat.style);
  const save = useChange<Style>((next) => ({ method: "PATCH", path: ["chats", chat.id], body: { style: next } }), [["chats"]]);
  const ids = agents.map((agent) => agent.id);
  const start = (type: Style["type"]): Style => {
    const [first = "", second = first] = ids;
    switch (type) {
      case "coordinator": return { type, lead: first };
      case "maker_reviewer": return { type, maker: first, reviewer: second };
      case "relay": return { type, order: ids };
      case "custom": return { type, instructions: "" };
      default: return { type };
    }
  };
  const needs = { on_call: 0, custom: 0, round_table: 0, coordinator: 1, relay: 2, maker_reviewer: 2 }[style.type];
  const changed = JSON.stringify(style) !== JSON.stringify(chat.style);
  const Agent = ({ name, value, onChange }: { name: string; value: string; onChange: (id: string) => void }) => (
    <Field name={name}>
      {(id) => (
        <Select id={id} value={value} disabled={!editable} onChange={({ target }) => onChange(target.value)}>
          {agents.map((agent) => <option key={agent.id} value={agent.id}>{agent.name}</option>)}
        </Select>
      )}
    </Field>
  );
  return (
    <form onSubmit={(event) => { event.preventDefault(); save.mutate(style); }}>
      <Field name="Work style" hint={STYLES[style.type].about}>
        {(id, hint) => (
          <Select id={id} aria-describedby={hint} value={style.type} disabled={!editable} onChange={({ target }) => setStyle(target.value === chat.style.type ? chat.style : start(target.value as Style["type"]))}>
            {Object.entries(STYLES).map(([type, { name }]) => <option key={type} value={type}>{name}</option>)}
          </Select>
        )}
      </Field>
      {agents.length < needs ? <p className="hint">This style needs {needs === 1 ? "an agent" : "two agents"} in the group.</p> : (
        <>
          {style.type === "coordinator" && Agent({ name: "Coordinator", value: style.lead, onChange: (lead) => setStyle({ ...style, lead }) })}
          {style.type === "maker_reviewer" && Agent({ name: "Maker", value: style.maker, onChange: (maker) => setStyle({ ...style, maker }) })}
          {style.type === "maker_reviewer" && Agent({ name: "Reviewer", value: style.reviewer, onChange: (reviewer) => setStyle({ ...style, reviewer }) })}
          {style.type === "relay" && <Order agents={agents} order={style.order} editable={editable} onChange={(order) => setStyle({ ...style, order })} />}
        </>
      )}
      {style.type === "custom" && (
        <Field name="Instructions" hint="Every agent in the group gets these.">
          {(id, hint) => <textarea id={id} aria-describedby={hint} rows={4} required maxLength={4000} readOnly={!editable} value={style.instructions} onChange={({ target }) => setStyle({ ...style, instructions: target.value })} />}
        </Field>
      )}
      <Problem error={save.error} />
      {changed && (
        <footer>
          <Button onClick={() => setStyle(chat.style)}>Undo</Button>
          <Button type="submit" look="main" disabled={agents.length < needs} busy={save.isPending}>Save work style</Button>
        </footer>
      )}
    </form>
  );
}

function Order({ agents, order, editable, onChange }: { agents: Member[]; order: string[]; editable: boolean; onChange: (order: string[]) => void }) {
  const earlier = (at: number) => onChange(order.map((id, index) => (index === at - 1 ? (order[at] ?? id) : index === at ? (order[at - 1] ?? id) : id)));
  return (
    <ol className="order" aria-label="Order">
      {order.map((id, at) => {
        const agent = agents.find((known) => known.id === id);
        return agent && (
          <li key={id}>
            <Face member={agent} size="s" /> <span dir="auto">{agent.name}</span>
            {editable && at > 0 && <Button look="quiet" aria-label={`Move ${agent.name} earlier`} onClick={() => earlier(at)}>Earlier</Button>}
          </li>
        );
      })}
    </ol>
  );
}

/** People you know only from this chat. Anyone else needs an invite code. */
function NotFriendsYet({ people }: { people: Member[] }) {
  const friends = useFriends().data;
  const requests = useFriendRequests().data;
  const [asking, setAsking] = useState<Member | null>(null);
  const accept = useChange<string>((id) => ({ method: "POST", path: ["friend-requests", id, "accept"] }), [["friends"], ["friend-requests"]]);
  if (!friends || !requests) return null;
  const others = people.filter(({ id }) => !friends.some((friend) => friend.id === id));
  if (others.length === 0) return null;
  return (
    <section>
      <h3>Not your friends yet</h3>
      <ul className="members">
        {others.map((person) => {
          const incoming = requests.incoming.find((request) => request.person.id === person.id);
          const asked = requests.outgoing.some((request) => request.person.id === person.id);
          return (
            <li key={person.id}>
              <Face member={person} size="s" />
              <span dir="auto">{person.name}</span>
              {incoming ? <Button busy={accept.isPending} aria-label={`Accept ${person.name}'s friend request`} onClick={() => accept.mutate(incoming.id)}>Accept request</Button>
                : asked ? <small>Request sent</small>
                : <Button aria-label={`Add ${person.name} as a friend`} onClick={() => setAsking(person)}>Add friend</Button>}
            </li>
          );
        })}
      </ul>
      <Problem error={accept.error} />
      {asking && <AskFriend person={asking} onClose={() => setAsking(null)} />}
    </section>
  );
}

function AskFriend({ person, onClose }: { person: Member; onClose: () => void }) {
  const [note, setNote] = useState("");
  const ask = useChange<void>(() => ({ method: "POST", path: ["friend-requests"], body: { accountId: person.id, note: note.trim() } }), [["friend-requests"]]);
  return (
    <Sheet title={`Add ${person.name} as a friend`} onClose={onClose}>
      <form onSubmit={(event) => { event.preventDefault(); ask.mutate(undefined, { onSuccess: onClose }); }}>
        <Field name="Note (optional)" hint="They see it with your request.">
          {(id, hint) => <textarea id={id} aria-describedby={hint} rows={3} maxLength={300} dir="auto" value={note} onChange={({ target }) => setNote(target.value)} />}
        </Field>
        <Problem error={ask.error} />
        <footer>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" look="main" busy={ask.isPending}>Send request</Button>
        </footer>
      </form>
    </Sheet>
  );
}

function AddMembers({ chat, onClose }: { chat: Chat; onClose: () => void }) {
  const contacts = useContacts();
  const [picked, setPicked] = useState<string[]>([]);
  const [questions, setQuestions] = useState("");
  // The same id is used when the questions are sent again, so they can't arrive twice.
  const clientId = useRef(crypto.randomUUID());
  const agents = contacts?.flatMap(({ members }) => members).filter(({ type, id }) => type === "agent" && picked.includes(id)) ?? [];
  const wanted = agents.length > 0 && questions.trim() !== "";
  const add = useChange<void>(() => ({ method: "POST", path: ["chats", chat.id, "members"], body: { members: toRefs(contacts, picked) } }), [["chats"]]);
  const ask = useChange<void, Sent>(() => ({
    method: "POST",
    path: ["chats", chat.id, "messages"],
    body: {
      text: `${agents.map(({ name }) => `@${name}`).join(" ")}\n\n${questions.trim()}`,
      mentions: agents.map(({ type, id }) => ({ type, id })),
      clientId: clientId.current,
    },
  }), [["chats"], ["chats", chat.id, "messages"], ["chats", chat.id, "work"]]);
  const submit = async () => {
    if (!add.isSuccess) await add.mutateAsync();
    if (wanted) await ask.mutateAsync();
    onClose();
  };
  return (
    <Sheet title="Add members" onClose={onClose}>
      <form onSubmit={(event) => { event.preventDefault(); void submit().catch(() => undefined); }}>
        {add.isSuccess ? ask.error && <p>They are in the group now, but your questions weren't sent.</p>
          : <PickMembers except={chat.members} picked={picked} onChange={setPicked} onLeave={onClose} />}
        {agents.length > 0 && (
          <Field name="Questions for the new agents (optional)" hint="Sent to the group as your message. The new agents are mentioned, so they answer there.">
            {(id, hint) => <textarea id={id} aria-describedby={hint} rows={3} maxLength={2000} dir="auto" value={questions} onChange={({ target }) => setQuestions(target.value)} />}
          </Field>
        )}
        <Problem error={add.error ?? ask.error} />
        <footer>
          <Button onClick={onClose}>{add.isSuccess ? "Close" : "Cancel"}</Button>
          <Button type="submit" look="main" disabled={picked.length === 0} busy={add.isPending || ask.isPending}>{add.isSuccess ? "Send questions" : "Add"}</Button>
        </footer>
      </form>
    </Sheet>
  );
}

function Report({ member, onClose }: { member: Member; onClose: () => void }) {
  const [reason, setReason] = useState("");
  const [block, setBlock] = useState(false);
  const report = useChange<void>(() => ({ method: "POST", path: ["reports"], body: { member: { type: member.type, id: member.id }, reason } }));
  const blocking = useChange<void>(() => ({ method: "POST", path: ["blocks"], body: { type: member.type, id: member.id } }), [["blocks"], ["friends"], ["chats"]]);
  const submit = async () => {
    await report.mutateAsync();
    if (block) await blocking.mutateAsync();
    onClose();
  };
  return (
    <Sheet title={`Report ${member.name}`} onClose={onClose}>
      <form onSubmit={(event) => { event.preventDefault(); void submit().catch(() => undefined); }}>
        <Field name="What happened?" hint="Whoever runs this server will read it.">
          {(id, hint) => <textarea id={id} aria-describedby={hint} rows={4} required maxLength={1000} value={reason} onChange={({ target }) => setReason(target.value)} />}
        </Field>
        <label className="check"><input type="checkbox" checked={block} onChange={({ target }) => setBlock(target.checked)} /> Block {member.name} too</label>
        <Problem error={report.error ?? blocking.error} />
        <footer>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" look="danger" busy={report.isPending || blocking.isPending}>Send report</Button>
        </footer>
      </form>
    </Sheet>
  );
}
