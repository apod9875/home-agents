import { createContext, useContext } from "react";
import type { Opened } from "./bridge";
import type { Account } from "./types";

export type View = "chats" | "agents" | "friends" | "settings";

interface Session {
  opened: Opened;
  /** After linking, recovering or changing the server. */
  reopen: (opened: Opened) => void;
  /** The same account with something changed. Unlike `reopen`, everything on screen stays. */
  update: (account: Partial<Account>) => void;
  online: boolean;
  view: View;
  goTo: (view: View) => void;
  chat: string | null;
  openChat: (id: string | null) => void;
}

export const SessionContext = createContext<Session | null>(null);

export function useSession(): Session {
  const session = useContext(SessionContext);
  if (!session) throw new Error("used outside the app shell");
  return session;
}

export const useMe = () => useSession().opened.account.id;
