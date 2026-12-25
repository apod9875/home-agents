import { beforeEach, expect, it, vi } from "vitest";
import { addMessage, onLive, queries } from "../src/data";
import type { Message } from "../src/types";

const message = (seq: number): Message => ({
  id: `m${seq}`, seq, chatId: "c", sender: { type: "agent", id: "a", name: "Ada" }, text: `${seq}`, replyTo: null,
  mentions: [], attachments: [], createdAt: seq, recalled: false,
});
const key = ["chats", "c", "messages"];
const shown = () => queries.getQueryData<{ pages: { messages: Message[] }[] }>(key)?.pages.map((page) => page.messages.map(({ seq }) => seq));

beforeEach(() => {
  queries.clear();
  queries.setQueryData(key, { pages: [{ messages: [message(3), message(4)], hasMore: true }, { messages: [message(1)], hasMore: false }], pageParams: [undefined, 3] });
});

it("adds a new message to the newest page", () => {
  addMessage(message(5));
  expect(shown()).toEqual([[3, 4, 5], [1]]);
});

it("ignores a message it already has, which arrives as an answer and live", () => {
  const refresh = vi.spyOn(queries, "invalidateQueries");
  addMessage(message(4));
  expect(shown()).toEqual([[3, 4], [1]]);
  expect(refresh).not.toHaveBeenCalled();
});

it("asks the server again when a message arrives out of order", () => {
  addMessage(message(6));
  const refresh = vi.spyOn(queries, "invalidateQueries");
  addMessage(message(5));
  expect(shown()).toEqual([[3, 4, 6], [1]]);
  expect(refresh).toHaveBeenCalledWith({ queryKey: key, exact: true });
});

it("refreshes everything after missed events", () => {
  queries.setQueryData(["agents"], []);
  onLive({ type: "resync" });
  expect(queries.getQueryCache().getAll().map(({ state }) => state.isInvalidated)).toEqual([true, true]);
});
