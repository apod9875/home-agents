// Server data for the screens. Live events keep it fresh.

import {
  type InfiniteData,
  QueryClient,
  useInfiniteQuery,
  useMutation,
  useQuery,
} from "@tanstack/react-query";
import { bridge, Failure, type Method, type Query } from "./bridge";
import type {
  Agent, ApiKey, Block, Chat, Device, Friend, FriendRequests, Invite, LiveEvent, Message, MessagePage, Note,
  SharedFile, Task, Ticket,
} from "./types";

export const queries = new QueryClient({
  defaultOptions: {
    queries: {
      // Live events say when something changed, so nothing needs to be asked for twice.
      staleTime: Infinity,
      refetchOnWindowFocus: false,
      retry: (count, error) => Failure.from(error).code === "network" && count < 3,
    },
  },
});

const PAGE = 50;

const get = <T,>(...path: string[]) => ({ queryKey: path, queryFn: () => bridge.api<T>("GET", path) });

export const useChats = () => useQuery(get<Chat[]>("chats"));
/** `watch` also keeps "last active" fresh, which has no live event. */
export const useAgents = (watch = false) =>
  useQuery({ ...get<Agent[]>("agents"), refetchOnMount: watch ? "always" : true, refetchInterval: watch && 30_000 });
export const useFriends = () => useQuery(get<Friend[]>("friends"));
export const useFriendRequests = () => useQuery(get<FriendRequests>("friend-requests"));
export const useInvites = () => useQuery(get<Invite[]>("invites"));
export const useBlocks = () => useQuery(get<Block[]>("blocks"));
export const useDevices = () => useQuery(get<Device[]>("devices"));
export const useApiKeys = () => useQuery(get<ApiKey[]>("api-keys"));
export const useWork = (chat: string) => useQuery(get<Ticket[]>("chats", chat, "work"));
export const useNotes = (chat: string) => useQuery(get<Note[]>("chats", chat, "notes"));
export const useTasks = (chat: string) => useQuery(get<Task[]>("chats", chat, "tasks"));
export const useFiles = (chat: string) => useQuery(get<SharedFile[]>("chats", chat, "files"));

type Pages = InfiniteData<MessagePage, number | undefined>;
const messagesKey = (chat: string) => ["chats", chat, "messages"];

export function useMessages(chat: string) {
  return useInfiniteQuery({
    queryKey: messagesKey(chat),
    initialPageParam: undefined as number | undefined,
    queryFn: ({ pageParam }) =>
      bridge.api<MessagePage>("GET", messagesKey(chat), { query: { before: pageParam, limit: PAGE } }),
    getNextPageParam: (page) => (page.hasMore ? page.messages[0]?.seq : undefined),
    // Pages arrive newest first, and each page is oldest first.
    select: (data) => data.pages.toReversed().flatMap((page) => page.messages),
  });
}

/** A change on the server. `refresh` names what it affects. */
export function useChange<Input = void, Output = unknown>(
  request: (input: Input) => { method: Method; path: string[]; query?: Query; body?: unknown },
  refresh: string[][] = [],
) {
  return useMutation<Output, Failure, Input>({
    mutationFn: async (input) => {
      const { method, path, ...options } = request(input);
      try {
        return await bridge.api<Output>(method, path, options);
      } catch (error) {
        throw Failure.from(error);
      }
    },
    onSettled: () => Promise.all(refresh.map((queryKey) => queries.invalidateQueries({ queryKey, exact: true }))),
  });
}

/** Put a new message into its open chat. It can arrive twice: as an answer and live. */
export function addMessage(message: Message): void {
  queries.setQueryData<Pages>(messagesKey(message.chatId), (data) => {
    const [newest, ...older] = data?.pages ?? [];
    if (!data || !newest || newest.messages.some((known) => known.seq >= message.seq)) {
      // Out of order or known already. The server's own order settles it.
      if (newest && !newest.messages.some((known) => known.id === message.id)) {
        void queries.invalidateQueries({ queryKey: messagesKey(message.chatId) });
      }
      return data;
    }
    return { ...data, pages: [{ ...newest, messages: [...newest.messages, message] }, ...older] };
  });
}

export function onLive(event: LiveEvent): void {
  const refresh = (...queryKey: string[]) => void queries.invalidateQueries({ queryKey, exact: true });
  switch (event.type) {
    case "message":
      addMessage(event.message);
      refresh("chats");
      refresh("chats", event.message.chatId, "work");
      if (event.message.attachments.length) refresh("chats", event.message.chatId, "files");
      break;
    case "recalled":
      refresh("chats");
      for (const part of ["messages", "work", "files"]) refresh("chats", event.chatId, part);
      break;
    case "work":
      refresh("chats", event.chatId, "work");
      refresh("chats");
      break;
    case "space":
      for (const part of ["notes", "tasks", "files"]) refresh("chats", event.chatId, part);
      break;
    case "chat":
      refresh("chats");
      refresh("chats", event.chatId, "work");
      break;
    case "read":
      refresh("chats");
      break;
    case "agents":
      refresh("agents");
      refresh("chats");
      break;
    case "friends":
      for (const part of ["friends", "friend-requests", "invites", "blocks"]) refresh(part);
      break;
    case "resync":
      void queries.invalidateQueries();
      break;
  }
}
