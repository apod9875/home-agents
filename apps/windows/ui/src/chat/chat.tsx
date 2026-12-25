import { PanelRight } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useChange, useChats, useMessages, useWork } from "../data";
import { useMe } from "../session";
import type { MarkRead, Message } from "../types";
import { Empty, Face, IconButton, Loading, Problem } from "../ui";
import { chatName, STYLES, whoAnswers } from "../words";
import { Composer } from "./composer";
import { Details } from "./details";
import { Rail } from "./rail";
import { Thread, type ThreadHandle } from "./thread";
import { Failure } from "../bridge";

export function ChatView({ id }: { id: string }) {
  const me = useMe();
  const chats = useChats();
  const chat = chats.data?.find((known) => known.id === id);
  const messages = useMessages(id);
  const work = useWork(id);
  const [replyTo, setReplyTo] = useState<Message | null>(null);
  const [details, setDetails] = useState(false);
  const thread = useRef<ThreadHandle>(null);

  // Reading is only counted while the person can see the chat.
  const { mutate: markRead } = useChange<number, MarkRead>(
    (seq) => ({ method: "PUT", path: ["chats", id, "read"], body: { seq } }),
    [["chats"]],
  );
  const lastSeq = messages.data?.at(-1)?.seq ?? 0;
  const unread = chat?.unread ?? 0;
  useEffect(() => {
    const read = () => document.hasFocus() && unread > 0 && lastSeq > 0 && markRead(lastSeq);
    read();
    window.addEventListener("focus", read);
    return () => window.removeEventListener("focus", read);
  }, [lastSeq, unread, markRead]);

  const others = useMemo(() => chat?.members.filter((member) => member.id !== me) ?? [], [chat, me]);
  const show = useCallback((messageId: string) => thread.current?.show(messageId), []);

  if (!chat) {
    return <main className="page centered">{chats.data ? <Empty title="This chat is gone"><p>You may have left it.</p></Empty> : <Loading />}</main>;
  }
  const watching = !chat.members.some((member) => member.id === me);
  return (
    <main className="chat" data-details={details || undefined}>
      <div className="conversation">
        <div className="chat-top">
          <header className="glass">
            <span className="faces" data-count={Math.min(others.length, 3)}>
              {others.slice(0, 3).map((member) => <Face key={member.id} member={member} size="s" />)}
            </span>
            <div>
              <h1 dir="auto">{chatName(chat, me)}</h1>
              <p>{chat.kind === "group" ? `${STYLES[chat.style.type].name}, ${chat.members.length} members` : watching ? "Your agents talking to each other" : "Direct chat"}</p>
            </div>
            <IconButton name={details ? "Hide details" : "Show details"} icon={PanelRight} aria-expanded={details} onClick={() => setDetails(!details)} />
          </header>
          {chat.members.some((member) => member.type === "agent") && <Rail tickets={work.data ?? []} hint={whoAnswers(chat)} onShow={show} />}
        </div>
        {messages.isPending ? <Loading rows={6} /> : (
          <Thread
            ref={thread}
            messages={messages.data ?? []}
            hasMore={messages.hasNextPage}
            loadingMore={messages.isFetchingNextPage}
            onMore={() => void messages.fetchNextPage()}
            onReply={watching ? undefined : setReplyTo}
          />
        )}
        <Problem error={messages.error && Failure.from(messages.error)} />
        {watching ? (
          <p className="composer-note glass">You're watching this chat. To join in, start a group with these agents.</p>
        ) : (
          <Composer chat={chat} replyTo={replyTo} onReplyDone={() => setReplyTo(null)} />
        )}
      </div>
      {details && <Details chat={chat} onClose={() => setDetails(false)} />}
    </main>
  );
}
