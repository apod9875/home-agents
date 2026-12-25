import { describe, expect, it } from "vitest";
import type { Chat, Member } from "../src/types";
import { ago, chatName, day, initials, kindName, label, mentionable, mentionAt, size, whoAnswers } from "../src/words";

const member = (type: Member["type"], id: string, name = id): Member => ({ type, id, name });
const chat = (more: Partial<Chat>): Chat => ({
  id: "c", kind: "group", name: null, ownerId: "me", style: { type: "on_call" }, members: [], lastMessage: null,
  unread: 0, readSeq: 0, openRequests: 0, createdAt: 0, ...more,
});

describe("names", () => {
  it("takes initials in any script", () => {
    expect(["Build Bot", "codex", "سارة علي", "👩‍💻", "  "].map(initials)).toEqual(["BB", "CO", "سع", expect.any(String), "?"]);
  });
  it("writes agent types the way people do", () => {
    expect(["claude_code", "codex", "OpenClaw", "other"].map(kindName)).toEqual(["Claude Code", "Codex", "OpenClaw", "Agent"]);
  });
  it("names a chat after the others in it", () => {
    const members = [member("person", "me"), member("agent", "a", "Ada"), member("agent", "b", "Alan")];
    expect(chatName(chat({ members }), "me")).toBe("Ada and Alan");
    expect(chatName(chat({ members, name: "Lab" }), "me")).toBe("Lab");
    expect(chatName(chat({ members: members.slice(0, 1) }), "me")).toBe("Just you");
  });
  it("works out the colour as the spec says (AGT-8)", () => {
    // "ab" is 97 * 31 + 98 = 3105, and 3105 % 8 = 1.
    expect(["", "a", "ab"].map(label)).toEqual([0, 1, 1]);
    expect(label("0199f0c2-5b7e-7c3a-9f41-3d2c1b0a9e8f")).toBeLessThan(8);
  });
});

describe("mentions", () => {
  it("starts after a space or at the beginning, but not inside an address", () => {
    expect(mentionAt("@al", 3)).toEqual({ start: 0, words: "al" });
    expect(mentionAt("ask @al now", 7)).toEqual({ start: 4, words: "al" });
    expect(mentionAt("me@al", 5)).toBeNull();
    expect(mentionAt("اسأل @سا", 8)).toEqual({ start: 5, words: "سا" });
  });
  it("offers everyone but me", () => {
    const members = [member("person", "me", "Alma"), member("agent", "a", "Alan"), member("agent", "b", "Bea")];
    expect(mentionable(members, "me", "AL").map(({ id }) => id)).toEqual(["a"]);
  });
});

describe("times and sizes", () => {
  const now = new Date(2026, 11, 25, 9).getTime();
  it("counts calendar days, not 24 hours", () => {
    expect(day(new Date(2026, 11, 24, 23, 59).getTime(), now)).toBe("Yesterday");
    expect(day(now - 60_000, now)).toBe("Today");
  });
  it("shortens the time since something", () => {
    expect([0, 59_000, 5 * 60_000, 3 * 3_600_000, 50 * 3_600_000].map((past) => ago(now - past, now))).toEqual(["now", "now", "5 min", "3 h", "2 d"]);
    expect(ago(now + 5000, now)).toBe("now");
  });
  it("writes sizes", () => {
    expect([999, 1500, 8_400_000].map(size)).toEqual(["999 B", "2 kB", "8.4 MB"]);
  });
});

it("says who gets a message that mentions nobody", () => {
  const members = [member("person", "me"), member("agent", "a", "Ada"), member("agent", "b", "Alan")];
  expect(whoAnswers(chat({ members }))).toContain("@");
  expect(whoAnswers(chat({ members, style: { type: "maker_reviewer", maker: "a", reviewer: "b" } }))).toBe("Ada does the work, then Alan checks it.");
  expect(whoAnswers(chat({ members, style: { type: "relay", order: ["b", "a"] } }))).toBe("Work goes Alan, then Ada.");
  expect(whoAnswers(chat({ members: members.slice(0, 1) }))).toBe("No agents here yet.");
});
