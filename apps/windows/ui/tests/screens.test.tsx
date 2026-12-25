import { QueryClientProvider } from "@tanstack/react-query";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, expect, it, vi } from "vitest";
import { Agents } from "../src/agents";
import { type Bridge, useBridge } from "../src/bridge";
import { Rail } from "../src/chat/rail";
import { Markdown } from "../src/chat/markdown";
import { queries } from "../src/data";
import type { Agent, Ticket, TicketStatus } from "../src/types";

beforeEach(() => {
  queries.clear();
  HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true; };
  HTMLDialogElement.prototype.close ??= function (this: HTMLDialogElement) { this.open = false; };
});

const ticket = (id: string, status: TicketStatus): Ticket => ({
  agent: { type: "agent", id, name: id }, messageId: `asked-${id}`, text: "Do it", reason: "mention", status, askedAt: 0,
  readAt: null, answeredAt: status === "done" ? 1 : null, answerId: status === "done" ? `answer-${id}` : null,
});

it("the rail shows whole tickets in order, and finished work gives way first", async () => {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockReturnValue(2 * 184 + 8);
  const onShow = vi.fn();
  render(<Rail tickets={[ticket("Done", "done"), ticket("Busy", "working"), ticket("Next", "waiting")]} hint="" onShow={onShow} />);
  const names = screen.getAllByRole("listitem").map((item) => item.querySelector(".ticket-name")?.textContent);
  expect(names).toEqual(["Next", "Busy"]);
  await userEvent.click(screen.getByRole("button", { name: /Busy/ }));
  expect(onShow).toHaveBeenCalledWith("asked-Busy");
  await userEvent.click(screen.getByRole("button", { name: "1 more" }));
  await userEvent.click(screen.getByRole("button", { name: /Done/ }));
  await waitFor(() => expect(onShow).toHaveBeenLastCalledWith("answer-Done"));
  expect(screen.queryByRole("dialog")).toBeNull();
});

it("agents from before never look newly connected, even when the list is slow", async () => {
  const agent = (id: string): Agent => ({ id, name: id, kind: "codex", intro: "", connected: true, createdAt: 0, lastSeenAt: null });
  let answer = (_: Agent[]) => {};
  const api = vi.fn((method: string, path: string[]) => (path[0] === "agents"
    ? new Promise((resolve) => { answer = resolve; })
    : Promise.resolve({ code: "AAAA-BBBB", message: "Set up with AAAA-BBBB", maxAgents: 10, expiresAt: 0, method })));
  useBridge({ api } as unknown as Bridge);
  render(<QueryClientProvider client={queries}><Agents /></QueryClientProvider>);
  await userEvent.click(screen.getByRole("button", { name: "Connect an agent" }));
  answer([agent("Old")]);
  await screen.findByText("Set up with AAAA-BBBB");
  expect(screen.queryByText(/is connected/)).toBeNull();
  queries.setQueryData(["agents"], [agent("Old"), agent("New")]);
  expect((await screen.findByText(/is connected/)).textContent).toContain("New is connected");
});

it("messages can't bring in web content or unsafe links", () => {
  const { container } = render(<Markdown text={'<img src=x onerror=alert(1)> ![pixel](https://example.com/p.png) [run](javascript:alert(1)) **safe**'} />);
  expect(container.querySelector("img, script, iframe")).toBeNull();
  expect([...container.querySelectorAll("a")].filter((link) => link.href.startsWith("javascript"))).toEqual([]);
  expect(container.querySelector("strong")?.textContent).toBe("safe");
});
