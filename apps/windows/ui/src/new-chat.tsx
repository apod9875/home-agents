import { useState } from "react";
import { useAgents, useChange, useFriends } from "./data";
import { useSession } from "./session";
import type { Chat, Member, MemberRef } from "./types";
import { Button, Face, Field, Loading, Problem, Sheet } from "./ui";

/** Your agents, your friends and the agents your friends share. */
export function useContacts(): { group: string; members: Member[] }[] | undefined {
  const agents = useAgents().data;
  const friends = useFriends().data;
  if (!agents || !friends) return undefined;
  return [
    { group: "Your agents", members: agents.map(({ id, name }) => ({ type: "agent" as const, id, name })) },
    { group: "Friends", members: friends.map(({ id, name }) => ({ type: "person" as const, id, name })) },
    ...friends.filter((friend) => friend.agents.length > 0).map((friend) => ({
      group: `${friend.name}'s agents`,
      members: friend.agents.map(({ id, name }) => ({ type: "agent" as const, id, name })),
    })),
  ].filter(({ members }) => members.length > 0);
}

export function PickMembers({ except = [], picked, onChange, onLeave }: {
  except?: Member[]; picked: string[]; onChange: (picked: string[]) => void; onLeave: () => void;
}) {
  const contacts = useContacts();
  const { goTo } = useSession();
  if (!contacts) return <Loading rows={3} />;
  const groups = contacts
    .map(({ group, members }) => ({ group, members: members.filter(({ id }) => !except.some((member) => member.id === id)) }))
    .filter(({ members }) => members.length > 0);
  if (groups.length === 0) {
    return <p>There's nobody to add yet. <button type="button" className="link" onClick={() => { onLeave(); goTo("agents"); }}>Connect an agent</button> or add a friend first.</p>;
  }
  return groups.map(({ group, members }) => (
    <fieldset key={group} className="pick">
      <legend>{group}</legend>
      {members.map((member) => (
        <label key={member.id}>
          <input type="checkbox" checked={picked.includes(member.id)} onChange={({ target }) =>
            onChange(target.checked ? [...picked, member.id] : picked.filter((id) => id !== member.id))} />
          <Face member={member} size="s" />
          <span dir="auto">{member.name}</span>
        </label>
      ))}
    </fieldset>
  ));
}

export function toRefs(contacts: ReturnType<typeof useContacts>, ids: string[]): MemberRef[] {
  const all = contacts?.flatMap(({ members }) => members) ?? [];
  return ids.flatMap((id) => all.filter((member) => member.id === id).map(({ type }) => ({ type, id })));
}

export function NewChat({ onClose }: { onClose: () => void }) {
  const { openChat } = useSession();
  const contacts = useContacts();
  const [picked, setPicked] = useState<string[]>([]);
  const [name, setName] = useState("");
  const group = picked.length > 1;
  const create = useChange<void, Chat>(() => ({
    method: "POST",
    path: ["chats"],
    body: { kind: group ? "group" : "direct", name: group ? name.trim() || null : null, members: toRefs(contacts, picked) },
  }), [["chats"]]);
  return (
    <Sheet title="New chat" onClose={onClose}>
      <form onSubmit={(event) => {
        event.preventDefault();
        create.mutate(undefined, { onSuccess: (chat) => { openChat(chat.id); onClose(); } });
      }}>
        <PickMembers picked={picked} onChange={setPicked} onLeave={onClose} />
        {group && (
          <Field name="Group name">
            {(id) => <input id={id} value={name} required maxLength={60} onChange={({ target }) => setName(target.value)} />}
          </Field>
        )}
        <Problem error={create.error} />
        <footer>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" look="main" disabled={picked.length === 0} busy={create.isPending}>{group ? "Create group" : "Start chat"}</Button>
        </footer>
      </form>
    </Sheet>
  );
}
