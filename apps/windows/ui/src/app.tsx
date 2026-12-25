import { Bot, MessagesSquare, Settings as Gear, Users, WifiOff } from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { Agents } from "./agents";
import { bridge, Failure, type Opened } from "./bridge";
import { ChatView } from "./chat/chat";
import { ChatList } from "./chat-list";
import { onLive, queries, useChats, useFriendRequests } from "./data";
import { Friends } from "./friends";
import { SessionContext, type View } from "./session";
import { ReturnForm, ServerForm, Settings } from "./settings";
import type { Account } from "./types";
import { Button, Empty, Problem } from "./ui";

const VIEWS = [
  { view: "chats", name: "Chats", icon: MessagesSquare },
  { view: "agents", name: "Agents", icon: Bot },
  { view: "friends", name: "Friends", icon: Users },
  { view: "settings", name: "Settings", icon: Gear },
] as const;

export function App() {
  const [opened, setOpened] = useState<Opened | null>(null);
  const [failure, setFailure] = useState<Failure | null>(null);
  const [online, setOnline] = useState(true);
  const [view, goTo] = useState<View>("chats");
  const [chat, setChat] = useState<string | null>(null);

  const open = useCallback((opening: Promise<Opened>) => {
    setFailure(null);
    return opening.then(setOpened, (error) => setFailure(Failure.from(error)));
  }, []);
  useEffect(() => void open(bridge.open()), [open]);
  useEffect(() => bridge.listen(onLive, setOnline), []);

  // The device was removed from its account on another device.
  useEffect(() => queries.getQueryCache().subscribe(({ query }) => {
    const error = query.state.error && Failure.from(query.state.error);
    if (error?.code === "unauthorized") {
      setOpened(null);
      setFailure(error);
    }
  }), []);

  const reopen = useCallback((next: Opened) => {
    queries.clear();
    setChat(null);
    setFailure(null);
    setOpened(next);
  }, []);
  const update = useCallback((account: Partial<Account>) => {
    setOpened((now) => now && { ...now, account: { ...now.account, ...account } });
  }, []);
  const openChat = useCallback((id: string | null) => {
    setChat(id);
    goTo("chats");
  }, []);

  if (failure) return <CannotOpen failure={failure} onOpened={reopen} onRetry={() => void open(bridge.open())} />;
  if (!opened) return <main className="cannot-open" aria-busy="true" />;
  return (
    <SessionContext value={{ opened, reopen, update, online, view, goTo, chat, openChat }}>
      <div className="shell" key={`${opened.server} ${opened.account.id}`}>
        <Sidebar view={view} goTo={goTo} online={online} />
        {view === "chats" && (chat ? <ChatView key={chat} id={chat} /> : <NoChat />)}
        {view === "agents" && <Agents />}
        {view === "friends" && <Friends />}
        {view === "settings" && <Settings />}
      </div>
    </SessionContext>
  );
}

function Sidebar({ view, goTo, online }: { view: View; goTo: (view: View) => void; online: boolean }) {
  const requests = useFriendRequests().data?.incoming.length ?? 0;
  return (
    <aside className="sidebar glass">
      <nav aria-label="Main">
        {VIEWS.map(({ view: target, name, icon: Icon }) => (
          <button key={target} type="button" aria-current={view === target ? "page" : undefined} onClick={() => goTo(target)}>
            <Icon aria-hidden="true" />
            {name}
            {target === "friends" && requests > 0 && <span className="count" aria-label={`${requests} new requests`}>{requests}</span>}
          </button>
        ))}
      </nav>
      <ChatList />
      {!online && (
        <p className="offline" role="status">
          <WifiOff aria-hidden="true" /> Connecting again. New messages will appear once it's back.
        </p>
      )}
    </aside>
  );
}

function NoChat() {
  const chats = useChats();
  if (!chats.data) return <main className="page" aria-busy="true" />;
  return (
    <main className="page centered">
      {chats.data.length > 0 ? (
        <Empty title="Choose a chat"><p>Or start a new one from the list.</p></Empty>
      ) : (
        <Agents.First />
      )}
    </main>
  );
}

function CannotOpen({ failure, onOpened, onRetry }: { failure: Failure; onOpened: (opened: Opened) => void; onRetry: () => void }) {
  const [error, setError] = useState<Failure | null>(null);
  const start = () => bridge.startOver().then(onOpened, (reason) => setError(Failure.from(reason)));
  if (failure.code === "unauthorized") {
    return (
      <main className="cannot-open">
        <section className="glass panel">
          <h1>This device was removed</h1>
          <p>It no longer has access to its account. Bring the account back, or start again with an empty one.</p>
          <ReturnForm onOpened={onOpened} />
          <Problem error={error} />
          <Button onClick={() => void start()}>Start with an empty account</Button>
        </section>
      </main>
    );
  }
  return (
    <main className="cannot-open">
      <section className="glass panel">
        <h1>Can't reach your server</h1>
        <p>Home Agents needs its server to be running. Check the address, or try again.</p>
        <Problem error={failure} />
        <ServerForm onOpened={onOpened} />
        <Button onClick={onRetry}>Try again</Button>
      </section>
    </main>
  );
}
