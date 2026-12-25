import { ArrowDown, CornerUpLeft, Trash2 } from "lucide-react";
import { Fragment, memo, type Ref, useEffect, useImperativeHandle, useLayoutEffect, useRef, useState } from "react";
import { useChange } from "../data";
import { useMe } from "../session";
import type { Message } from "../types";
import { Button, Confirm, Empty, Face, IconButton } from "../ui";
import { day, time } from "../words";
import { Files } from "./files";
import { Markdown } from "./markdown";

const RECALL_MS = 2 * 60_000;
const TOGETHER_MS = 5 * 60_000;
const NEAR_END = 80;

export interface ThreadHandle { show: (messageId: string) => void }

export function Thread({ ref, messages, hasMore, loadingMore, onMore, onReply }: {
  ref: Ref<ThreadHandle>; messages: Message[]; hasMore: boolean; loadingMore: boolean;
  onMore: () => void; onReply?: (message: Message) => void;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const height = useRef(0);
  const first = useRef<string | undefined>(undefined);
  const [away, setAway] = useState(false);

  // Stay at the newest message, and don't jump when older ones load above.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element) return;
    const older = first.current !== undefined && first.current !== messages[0]?.id;
    if (older) element.scrollTop += element.scrollHeight - height.current;
    else if (!away) element.scrollTop = element.scrollHeight;
    height.current = element.scrollHeight;
    first.current = messages[0]?.id;
  }, [messages, away]);

  // Pictures and the window change the height after the first layout.
  useLayoutEffect(() => {
    const element = scroller.current;
    if (!element || !element.firstElementChild) return;
    const observer = new ResizeObserver(() => {
      if (!element.dataset.away) element.scrollTop = element.scrollHeight;
      height.current = element.scrollHeight;
    });
    observer.observe(element);
    observer.observe(element.firstElementChild);
    return () => observer.disconnect();
  }, []);

  const toEnd = () => scroller.current?.scrollTo({ top: scroller.current.scrollHeight });
  useImperativeHandle(ref, () => ({
    show(messageId) {
      const element = scroller.current?.querySelector<HTMLElement>(`[data-message="${CSS.escape(messageId)}"]`);
      element?.scrollIntoView({ block: "center" });
      element?.focus({ preventScroll: true });
    },
  }), []);

  return (
    <div className="thread-frame">
      <div
        ref={scroller}
        className="thread"
        data-away={away || undefined}
        tabIndex={-1}
        onScroll={({ currentTarget: at }) => {
          setAway(at.scrollHeight - at.scrollTop - at.clientHeight > NEAR_END);
          if (at.scrollTop < 200 && hasMore && !loadingMore) onMore();
        }}
      >
        <div className="messages" role="log" aria-label="Messages">
          {hasMore && <Button look="quiet" busy={loadingMore} onClick={onMore}>Show earlier messages</Button>}
          {messages.length === 0 && <Empty title="No messages yet" />}
          {messages.map((message, index) => {
            const before = messages[index - 1];
            const newDay = !before || day(before.createdAt) !== day(message.createdAt);
            const together = !newDay && before.sender.id === message.sender.id && !message.replyTo && message.createdAt - before.createdAt < TOGETHER_MS;
            return (
              <Fragment key={message.id}>
                {newDay && <h3 className="day">{day(message.createdAt)}</h3>}
                <Row message={message} together={together} original={message.replyTo ? messages.find(({ id }) => id === message.replyTo) : undefined} onReply={onReply} />
              </Fragment>
            );
          })}
        </div>
      </div>
      {away && <Button className="to-end" icon={ArrowDown} onClick={toEnd}>Newest</Button>}
    </div>
  );
}

/** True until the time to recall a message runs out. */
function useRecent(at: number, wanted: boolean): boolean {
  const [recent, setRecent] = useState(() => wanted && Date.now() - at < RECALL_MS);
  useEffect(() => {
    const left = at + RECALL_MS - Date.now();
    setRecent(wanted && left > 0);
    if (!wanted || left <= 0) return;
    const timer = window.setTimeout(() => setRecent(false), left);
    return () => window.clearTimeout(timer);
  }, [at, wanted]);
  return recent;
}

const Row = memo(function Row({ message, together, original, onReply }: { message: Message; together: boolean; original?: Message; onReply?: (message: Message) => void }) {
  const me = useMe();
  const mine = message.sender.id === me;
  const recall = useChange<void>(() => ({ method: "DELETE", path: ["messages", message.id] }), [["chats"], ["chats", message.chatId, "messages"]]);
  const [recalling, setRecalling] = useState(false);
  const canRecall = useRecent(message.createdAt, mine && !message.recalled);
  return (
    <article className={`message ${message.sender.type} ${mine ? "mine" : ""} ${together ? "together" : ""}`} data-message={message.id} tabIndex={-1}>
      {!mine && (together ? <span /> : <Face member={message.sender} />)}
      <div className="message-main">
        {!together && (
          <header>
            <strong dir="auto">{mine ? "You" : message.sender.name}</strong>
            {message.sender.type === "agent" && <span className="kind">Agent</span>}
            <time dateTime={new Date(message.createdAt).toISOString()}>{time(message.createdAt)}</time>
          </header>
        )}
        {message.replyTo && <p className="quoted" dir="auto">{original ? `${original.sender.name}: ${original.text.slice(0, 120) || "A file"}` : "An earlier message"}</p>}
        {message.recalled ? <p className="recalled">Message recalled</p> : (
          <div className="message-line">
            <div className="message-body">
              {message.text && <Markdown text={message.text} />}
              {message.attachments.length > 0 && <Files files={message.attachments} />}
            </div>
            <div className="message-actions">
              {onReply && <IconButton name="Reply" icon={CornerUpLeft} onClick={() => onReply(message)} />}
              {canRecall && <IconButton name="Recall for everyone" icon={Trash2} onClick={() => setRecalling(true)} />}
            </div>
          </div>
        )}
        {recalling && !message.recalled && (
          <Confirm title="Recall this message?" action="Recall" busy={recall.isPending} error={recall.error} onClose={() => setRecalling(false)} onConfirm={() => recall.mutate()}>
            It disappears for everyone. An agent may have read it already.
          </Confirm>
        )}
      </div>
    </article>
  );
});
