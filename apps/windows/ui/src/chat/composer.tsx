import { ArrowUp, Paperclip, X } from "lucide-react";
import { type KeyboardEvent, useEffect, useId, useLayoutEffect, useRef, useState } from "react";
import { bridge, Failure } from "../bridge";
import { addMessage, useChange } from "../data";
import { useMe } from "../session";
import type { Attachment, Chat, Message, Sent } from "../types";
import { Button, Face, IconButton, Problem } from "../ui";
import { mentionAt, mentionable, size } from "../words";

const FILES_MAX = 10;

interface Draft { key: string; name: string; size: number; file?: Attachment; error?: Failure }

export function Composer({ chat, replyTo, onReplyDone }: { chat: Chat; replyTo: Message | null; onReplyDone: () => void }) {
  const me = useMe();
  const [text, setText] = useState("");
  const [caret, setCaret] = useState(0);
  const [choice, setChoice] = useState(0);
  const [closed, setClosed] = useState(false);
  const [drafts, setDrafts] = useState<Draft[]>([]);
  const [paused, setPaused] = useState(false);
  const input = useRef<HTMLTextAreaElement>(null);
  const picker = useRef<HTMLInputElement>(null);
  // The same id is used when a failed send is tried again, so it can't arrive twice.
  const clientId = useRef(crypto.randomUUID());
  const list = useId();

  const mention = closed ? null : mentionAt(text, caret);
  const found = mention ? mentionable(chat.members, me, mention.words) : [];
  const chosen = found[Math.min(choice, found.length - 1)];

  const send = useChange<void, Sent>(() => ({
    method: "POST",
    path: ["chats", chat.id, "messages"],
    body: {
      text,
      replyTo: replyTo?.id ?? null,
      attachments: drafts.flatMap((draft) => (draft.file ? [draft.file.id] : [])),
      clientId: clientId.current,
    },
  }), [["chats"], ["chats", chat.id, "work"]]);

  useEffect(() => input.current?.focus(), [replyTo]);
  useLayoutEffect(() => {
    const element = input.current;
    if (!element) return;
    element.style.height = "auto";
    element.style.height = `${element.scrollHeight}px`;
  }, [text]);

  const uploading = drafts.some((draft) => !draft.file && !draft.error);
  const ready = !uploading && !send.isPending && (text.trim() !== "" || drafts.some((draft) => draft.file));
  const submit = () => {
    if (!ready) return;
    send.mutate(undefined, {
      onSuccess: (sent) => {
        addMessage(sent.message);
        clientId.current = crypto.randomUUID();
        setPaused(sent.paused);
        setText("");
        setDrafts([]);
        onReplyDone();
        input.current?.focus();
      },
    });
  };

  const attach = (files: Iterable<File>) => {
    for (const file of [...files].slice(0, FILES_MAX - drafts.length)) {
      const key = crypto.randomUUID();
      const change = (part: Partial<Draft>) => setDrafts((all) => all.map((draft) => (draft.key === key ? { ...draft, ...part } : draft)));
      setDrafts((all) => [...all, { key, name: file.name, size: file.size }]);
      bridge.upload(file).then((uploaded) => change({ file: uploaded }), (error) => change({ error: Failure.from(error) }));
    }
  };

  const complete = (name: string) => {
    if (!mention) return;
    const next = `${text.slice(0, mention.start)}@${name} ${text.slice(caret)}`;
    const at = mention.start + name.length + 2;
    setText(next);
    setCaret(at);
    setChoice(0);
    requestAnimationFrame(() => {
      input.current?.focus();
      input.current?.setSelectionRange(at, at);
    });
  };

  const onKeyDown = (event: KeyboardEvent) => {
    // Enter also confirms a word in Arabic, Chinese or Japanese input.
    if (event.nativeEvent.isComposing) return;
    if (chosen) {
      if (event.key === "ArrowDown" || event.key === "ArrowUp") {
        event.preventDefault();
        setChoice((at) => (at + (event.key === "ArrowDown" ? 1 : -1) + found.length) % found.length);
        return;
      }
      if (event.key === "Enter" || event.key === "Tab") {
        event.preventDefault();
        complete(chosen.name);
        return;
      }
      if (event.key === "Escape") {
        event.preventDefault();
        setClosed(true);
        return;
      }
    }
    if (event.key === "Enter" && !event.shiftKey) {
      event.preventDefault();
      submit();
    } else if (event.key === "Escape" && replyTo) {
      onReplyDone();
    }
  };

  return (
    <form
      className="composer glass"
      onSubmit={(event) => {
        event.preventDefault();
        submit();
      }}
      onDragOver={(event) => event.preventDefault()}
      onDrop={(event) => {
        event.preventDefault();
        attach(event.dataTransfer.files);
      }}
    >
      {mention && found.length > 0 && (
        <ul id={list} role="listbox" aria-label="Mention" className="mentions glass">
          {found.map((member) => (
            <li key={member.id} id={`${list}-${member.id}`} role="option" aria-selected={member === chosen} onPointerDown={(event) => {
              event.preventDefault();
              complete(member.name);
            }}>
              <Face member={member} size="s" /> <span dir="auto">{member.name}</span> <small>{member.type === "agent" ? "Agent" : "Person"}</small>
            </li>
          ))}
        </ul>
      )}
      {replyTo && (
        <p className="replying">
          <span dir="auto">Replying to {replyTo.sender.id === me ? "yourself" : replyTo.sender.name}: {replyTo.text.slice(0, 100) || "a file"}</span>
          <IconButton name="Stop replying" icon={X} onClick={onReplyDone} />
        </p>
      )}
      {drafts.length > 0 && (
        <ul className="drafts">
          {drafts.map((draft) => (
            <li key={draft.key} className={draft.error ? "failed" : ""}>
              <span dir="auto">{draft.name}</span>
              <small>{draft.error ? draft.error.message : draft.file ? size(draft.size) : "Uploading"}</small>
              <IconButton name={`Remove ${draft.name}`} icon={X} onClick={() => setDrafts((all) => all.filter(({ key }) => key !== draft.key))} />
            </li>
          ))}
        </ul>
      )}
      {paused && <p className="hint">The agents have answered each other many times in a row, so they're paused until you write.</p>}
      <Problem error={send.error}>Your message is still here.</Problem>
      <div className="composer-row">
        <IconButton name="Attach files" icon={Paperclip} onClick={() => picker.current?.click()} />
        <input ref={picker} type="file" multiple hidden onChange={(event) => {
          attach(event.target.files ?? []);
          event.target.value = "";
        }} />
        <textarea
          ref={input}
          rows={1}
          dir="auto"
          value={text}
          maxLength={10_000}
          placeholder="Write a message"
          aria-label="Message"
          role="combobox"
          aria-expanded={found.length > 0}
          aria-controls={list}
          aria-autocomplete="list"
          aria-activedescendant={chosen && `${list}-${chosen.id}`}
          onChange={(event) => {
            setText(event.target.value);
            setCaret(event.target.selectionStart);
            setClosed(false);
            setChoice(0);
          }}
          onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
          onKeyDown={onKeyDown}
          onPaste={(event) => event.clipboardData.files.length > 0 && attach(event.clipboardData.files)}
        />
        <Button type="submit" look="main" icon={ArrowUp} disabled={!ready} busy={send.isPending}>Send</Button>
      </div>
    </form>
  );
}
