// Changes that arrive while an older answer is still on its way.

import { InfiniteQueryObserver, QueryClientProvider, QueryObserver } from "@tanstack/react-query";
import { renderHook } from "@testing-library/react";
import { createElement, type ReactNode } from "react";
import { afterEach, expect, it, vi } from "vitest";
import { type Bridge, useBridge } from "../src/bridge";
import { onLive, queries, useChange } from "../src/data";
import type { Message, MessagePage } from "../src/types";

afterEach(() => queries.clear());

/** A server whose answers are sent by hand, in the order they were asked for. */
function slowServer<T>() {
  const waiting: ((answer: T) => void)[] = [];
  const ask = vi.fn(() => new Promise<T>((resolve) => void waiting.push(resolve)));
  const answer = async (value: T) => {
    await vi.waitFor(() => expect(waiting.length).toBeGreaterThan(0));
    waiting.shift()!(value);
    await new Promise((done) => setTimeout(done));
  };
  return { ask, answer };
}

const message = (seq: number) => ({ id: `m${seq}`, seq, chatId: "c", attachments: [] }) as unknown as Message;
const page = (seqs: number[], hasMore = false): MessagePage => ({ messages: seqs.map(message), hasMore });

it("an agent that connects during the first load is not missed", async () => {
  const { ask, answer } = slowServer<string[]>();
  const list = new QueryObserver(queries, { queryKey: ["agents"], queryFn: ask });
  const stop = list.subscribe(() => {});
  onLive({ type: "agents" });
  onLive({ type: "agents" });
  await answer(["Maker"]);
  await answer(["Maker", "Reviewer"]);
  expect(list.getCurrentResult().data).toEqual(["Maker", "Reviewer"]);
  expect(ask).toHaveBeenCalledTimes(2);
  stop();
});

it("a message that arrives while the chat or its older messages load is kept", async () => {
  const { ask, answer } = slowServer<MessagePage>();
  const chat = new InfiniteQueryObserver(queries, {
    queryKey: ["chats", "c", "messages"], queryFn: ask, initialPageParam: undefined as number | undefined,
    getNextPageParam: (last: MessagePage) => (last.hasMore ? last.messages[0]?.seq : undefined),
  });
  const stop = chat.subscribe(() => {});
  const shown = () => chat.getCurrentResult().data?.pages.toReversed().flatMap(({ messages }) => messages.map(({ seq }) => seq));

  onLive({ type: "message", message: message(5) });
  await answer(page([3, 4], true));
  await answer(page([3, 4, 5], true));
  expect(shown()).toEqual([3, 4, 5]);

  void chat.fetchNextPage();
  onLive({ type: "message", message: message(6) });
  expect(shown()).toEqual([3, 4, 5, 6]);
  await answer(page([1, 2]));
  await answer(page([3, 4, 5, 6], true));
  await answer(page([1, 2]));
  expect(shown()).toEqual([1, 2, 3, 4, 5, 6]);
  stop();
});

it("what follows a change happens even when its button is gone", async () => {
  const { ask, answer } = slowServer<{ id: string }>();
  useBridge({ api: ask } as unknown as Bridge);
  const then = vi.fn();
  const wrapper = ({ children }: { children: ReactNode }) => createElement(QueryClientProvider, { client: queries }, children);
  const { result, unmount } = renderHook(() => useChange<void, { id: string }>(() => ({ method: "POST", path: ["chats"] }), [["chats"]], then), { wrapper });
  result.current.mutate();
  unmount();
  await answer({ id: "new" });
  await vi.waitFor(() => expect(then).toHaveBeenCalledWith({ id: "new" }, undefined));
});
