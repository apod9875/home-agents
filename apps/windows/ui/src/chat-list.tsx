import { Plus } from "lucide-react";
import { useState } from "react";
import { useChats } from "./data";
import { NewChat } from "./new-chat";
import { useMe, useSession } from "./session";
import type { Chat, Message } from "./types";
import { Face, IconButton, Loading, Problem } from "./ui";
import { chatName, when } from "./words";
import { Failure } from "./bridge";

export function ChatList() {
  const { data: chats, error } = useChats();
  const [adding, setAdding] = useState(false);
  return (
    <section className="chat-list" aria-label="Chats">
      <header>
        <h2>Chats</h2>
        <IconButton name="New chat" icon={Plus} onClick={() => setAdding(true)} />
      </header>
      {!chats && !error && <Loading />}
      <Problem error={error && Failure.from(error)} />
      <ul>{chats?.map((chat) => <Row key={chat.id} chat={chat} />)}</ul>
      {chats?.length === 0 && <p className="hint">Your chats will be listed here.</p>}
      {adding && <NewChat onClose={() => setAdding(false)} />}
    </section>
  );
}

function preview(message: Message, me: string, group: boolean): string {
  if (message.recalled) return "Message recalled";
  const words = message.text.replace(/[#*_`>~]+/g, "").replace(/\s+/g, " ").trim() || message.attachments.map((file) => file.name).join(", ");
  if (message.sender.id === me) return `You: ${words}`;
  return group ? `${message.sender.name}: ${words}` : words;
}

function Row({ chat }: { chat: Chat }) {
  const me = useMe();
  const { chat: current, openChat, view } = useSession();
  const others = chat.members.filter((member) => member.id !== me);
  const last = chat.lastMessage;
  return (
    <li>
      <button type="button" className="chat-row" aria-current={view === "chats" && current === chat.id ? "true" : undefined} onClick={() => openChat(chat.id)}>
        <span className="faces" data-count={Math.min(others.length, 3)}>
          {others.slice(0, 3).map((member) => <Face key={member.id} member={member} size={others.length > 1 ? "s" : "m"} />)}
        </span>
        <span className="chat-row-text">
          <span className="chat-row-top">
            <strong dir="auto">{chatName(chat, me)}</strong>
            {last && <time dateTime={new Date(last.createdAt).toISOString()}>{when(last.createdAt)}</time>}
          </span>
          <span className="chat-row-bottom">
            <span dir="auto">{last ? preview(last, me, chat.kind === "group") : "No messages yet"}</span>
            {chat.openRequests > 0 && <span className="open-work" title="Agents with work to answer">{chat.openRequests} at work</span>}
            {chat.unread > 0 && <span className="count" aria-label={`${chat.unread} unread`}>{chat.unread > 99 ? "99+" : chat.unread}</span>}
          </span>
        </span>
      </button>
    </li>
  );
}
