// Server data for the screens. Live events keep it fresh.

import {
  hashKey,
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
      // The server may be on this computer or this network, so being offline doesn't matter.
      networkMode: "always",
      retry: (count, error) => Failure.from(error).code === "network" && count < 3,
    },
  },
});

const PAGE = 50;

const waiting = new Map<string, Promise<void>>();

/**
 * Ask again for something that changed. An answer already on its way may be older than
 * the change, so then this asks once more after it, however many changes came in between.
 */
export function refresh(...queryKey: string[]): Promise<void> {
  const ask = () => queries.invalidateQueries({ queryKey, exact: true });
  const hash = hashKey(queryKey);
  const query = queries.getQueryCache().get(hash);
  if (query?.state.fetchStatus !== "fetching") return ask();
  const next = waiting.get(hash) ?? Promise.resolve(query.promise).catch(() => {}).then(() => {
    waiting.delete(hash);
    return ask();
  });
  waiting.set(hash, next);
  return next;
}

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

/**
 * A change on the server. `affects` names what to ask for again. `then` runs after that,
 * even if the button that started the change is no longer on screen. The callbacks of
 * `mutate` don't, so they are only for the button's own screen.
 */
export function useChange<Input = void, Output = unknown>(
  request: (input: Input) => { method: Method; path: string[]; query?: Query; body?: unknown },
  affects: string[][] = [],
  then?: (output: Output, input: Input) => void,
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
    onSettled: async (output, error, input) => {
      await Promise.all(affects.map((queryKey) => refresh(...queryKey)));
      if (!error) then?.(output as Output, input);
    },
  });
}

/** Put a new message into its open chat. It can arrive twice: as an answer and live. */
export function addMessage(message: Message): void {
  const queryKey = messagesKey(message.chatId);
  const data = queries.getQueryData<Pages>(queryKey);
  const [newest, ...older] = data?.pages ?? [];
  if (newest?.messages.some(({ id }) => id === message.id)) return;
  const follows = newest?.messages.every(({ seq }) => seq < message.seq);
  if (data && newest && follows) {
    queries.setQueryData<Pages>(queryKey, { ...data, pages: [{ ...newest, messages: [...newest.messages, message] }, ...older] });
  }
  // Out of order, or an answer without it is on its way. The server's own order settles it.
  if (!follows || queries.isFetching({ queryKey, exact: true })) void refresh(...queryKey);
}

export function onLive(event: LiveEvent): void {
  switch (event.type) {
    case "message":
      addMessage(event.message);
      void refresh("chats");
      void refresh("chats", event.message.chatId, "work");
      if (event.message.attachments.length) void refresh("chats", event.message.chatId, "files");
      break;
    case "recalled":
      void refresh("chats");
      for (const part of ["messages", "work", "files"]) void refresh("chats", event.chatId, part);
      break;
    case "work":
      void refresh("chats", event.chatId, "work");
      void refresh("chats");
      break;
    case "space":
      for (const part of ["notes", "tasks", "files"]) void refresh("chats", event.chatId, part);
      break;
    case "chat":
      void refresh("chats");
      void refresh("chats", event.chatId, "work");
      break;
    case "read":
      void refresh("chats");
      break;
    case "agents":
      void refresh("agents");
      void refresh("chats");
      break;
    case "friends":
      for (const part of ["friends", "friend-requests", "invites", "blocks"]) void refresh(part);
      break;
    case "resync":
      for (const { queryKey } of queries.getQueryCache().getAll()) void refresh(...(queryKey as string[]));
      break;
  }
}
