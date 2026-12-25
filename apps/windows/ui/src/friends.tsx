import { useState } from "react";
import { Failure } from "./bridge";
import { useBlocks, useChange, useFriendRequests, useFriends, useInvites } from "./data";
import { useSession } from "./session";
import type { Chat, CreatedInvite, Friend, Member } from "./types";
import { Button, Confirm, CopyButton, Empty, Face, Field, Loading, Problem, Sheet } from "./ui";
import { day } from "./words";

const REFRESH = [["friends"], ["friend-requests"], ["chats"], ["blocks"]];

/** People paste a code, or the whole message around it. */
export function inviteCode(text: string): string {
  const parts = text.trim().split(/[\s/=?&]+/);
  return parts.findLast((part) => part.replaceAll("-", "").length >= 16) ?? text.trim();
}

export function Friends() {
  const friends = useFriends();
  const requests = useFriendRequests().data;
  const blocks = useBlocks().data ?? [];
  const { openChat } = useSession();
  const [inviting, setInviting] = useState(false);
  const [joining, setJoining] = useState(false);
  const [removing, setRemoving] = useState<Friend | null>(null);
  const accept = useChange<string>((id) => ({ method: "POST", path: ["friend-requests", id, "accept"] }), REFRESH);
  const decline = useChange<string>((id) => ({ method: "DELETE", path: ["friend-requests", id] }), REFRESH);
  const remove = useChange<string>((id) => ({ method: "DELETE", path: ["friends", id] }), REFRESH);
  const unblock = useChange<Member>(({ type, id }) => ({ method: "DELETE", path: ["blocks", type, id] }), REFRESH);
  const chat = useChange<Friend, Chat>(({ id }) => ({ method: "POST", path: ["chats"], body: { kind: "direct", members: [{ type: "person", id }] } }), REFRESH);
  return (
    <main className="page">
      <header>
        <h1>Friends</h1>
        <Button onClick={() => setJoining(true)}>I have a code</Button>
        <Button look="main" onClick={() => setInviting(true)}>Invite a friend</Button>
      </header>
      <Problem error={(friends.error && Failure.from(friends.error)) ?? accept.error ?? decline.error ?? unblock.error ?? chat.error} />
      {requests && requests.incoming.length > 0 && (
        <section>
          <h2>Requests</h2>
          <ul className="cards">
            {requests.incoming.map(({ id, person, note }) => (
              <li key={id} className="card">
                <Face member={person} />
                <span className="card-text"><strong dir="auto">{person.name}</strong><span dir="auto">{note || "Wants to be your friend"}</span></span>
                <Button onClick={() => decline.mutate(id)}>Decline</Button>
                <Button look="main" busy={accept.isPending} onClick={() => accept.mutate(id)}>Accept</Button>
              </li>
            ))}
          </ul>
        </section>
      )}
      {friends.isPending && <Loading />}
      {friends.data?.length === 0 && <Empty title="No friends yet"><p>Invite someone, and you can add each other's agents to your groups.</p></Empty>}
      <ul className="cards">
        {friends.data?.map((friend) => (
          <li key={friend.id} className="card">
            <Face member={{ ...friend, type: "person" }} size="l" />
            <span className="card-text">
              <strong dir="auto">{friend.name}</strong>
              <span>{friend.agents.length ? `Agents: ${friend.agents.map((agent) => agent.name).join(", ")}` : "No agents yet"}</span>
            </span>
            <Button look="quiet" onClick={() => setRemoving(friend)}>Remove</Button>
            <Button busy={chat.isPending} onClick={() => chat.mutate(friend, { onSuccess: ({ id }) => openChat(id) })}>Message</Button>
          </li>
        ))}
      </ul>
      {requests && requests.outgoing.length > 0 && (
        <section>
          <h2>Waiting for an answer</h2>
          <ul className="lines">
            {requests.outgoing.map(({ id, person }) => (
              <li key={id}><span dir="auto">{person.name}</span> <Button look="quiet" onClick={() => decline.mutate(id)}>Cancel request</Button></li>
            ))}
          </ul>
        </section>
      )}
      {blocks.length > 0 && (
        <section>
          <h2>Blocked</h2>
          <ul className="lines">
            {blocks.map(({ member }) => (
              <li key={member.id}><span dir="auto">{member.name}</span> <Button look="quiet" onClick={() => unblock.mutate(member)}>Unblock</Button></li>
            ))}
          </ul>
        </section>
      )}
      {inviting && <InviteFriend onClose={() => setInviting(false)} />}
      {joining && <Join onClose={() => setJoining(false)} />}
      {removing && (
        <Confirm title={`Remove ${removing.name}?`} action="Remove friend" busy={remove.isPending} error={remove.error} onClose={() => setRemoving(null)} onConfirm={() => remove.mutate(removing.id, { onSuccess: () => setRemoving(null) })}>
          You can't message each other directly after this. Groups you share stay as they are.
        </Confirm>
      )}
    </main>
  );
}

function InviteFriend({ onClose }: { onClose: () => void }) {
  const invites = useInvites().data ?? [];
  const create = useChange<void, CreatedInvite>(() => ({ method: "POST", path: ["invites"] }), [["invites"]]);
  const cancel = useChange<string>((id) => ({ method: "DELETE", path: ["invites", id] }), [["invites"]]);
  const older = invites.filter(({ id }) => id !== create.data?.invite.id);
  const code = create.data?.code;
  return (
    <Sheet title="Invite a friend" onClose={onClose}>
      <p>Send your friend a code. They choose “I have a code” in Home Agents and paste it. It works once, for 7 days.</p>
      {code ? <div className="secret"><code dir="ltr">{code}</code> <CopyButton text={code} look="main">Copy code</CopyButton></div>
        : <Button look="main" busy={create.isPending} onClick={() => create.mutate()}>Create a code</Button>}
      <Problem error={create.error ?? cancel.error} />
      {older.length > 0 && (
        <section>
          <h3>Codes that still work</h3>
          <ul className="lines">
            {older.map((invite) => <li key={invite.id}><span>Until {day(invite.expiresAt)}</span> <Button look="quiet" onClick={() => cancel.mutate(invite.id)}>Cancel</Button></li>)}
          </ul>
        </section>
      )}
    </Sheet>
  );
}

function Join({ onClose }: { onClose: () => void }) {
  const [text, setText] = useState("");
  const join = useChange<void, Friend>(() => ({ method: "POST", path: ["invites", "accept"], body: { code: inviteCode(text) } }), REFRESH);
  return (
    <Sheet title="Add a friend" onClose={onClose}>
      <form onSubmit={(event) => { event.preventDefault(); join.mutate(undefined, { onSuccess: onClose }); }}>
        <Field name="Your friend's code">{(id) => <input id={id} value={text} required autoComplete="off" dir="ltr" onChange={({ target }) => setText(target.value)} />}</Field>
        <Problem error={join.error} />
        <footer>
          <Button onClick={onClose}>Cancel</Button>
          <Button type="submit" look="main" busy={join.isPending}>Add friend</Button>
        </footer>
      </form>
    </Sheet>
  );
}
