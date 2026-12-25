// Names, times and sizes, written the way people read them.

import type { Chat, Member, MemberRef, Style } from "./types";

export function chatName(chat: Chat, me: string): string {
  if (chat.name) return chat.name;
  const others = chat.members.filter((member) => member.id !== me);
  return others.map((member) => member.name).join(" and ") || "Just you";
}

export const same = (a: MemberRef, b: MemberRef) => a.type === b.type && a.id === b.id;

export function initials(name: string): string {
  const words = name.trim().split(/[\s_-]+/).filter(Boolean);
  const letters = words.length > 1 ? [words[0], words.at(-1)].map((word) => [...(word ?? "")][0]) : [...name.trim()].slice(0, 2);
  return letters.join("").toLocaleUpperCase() || "?";
}

const clock = new Intl.DateTimeFormat(undefined, { hour: "numeric", minute: "2-digit" });
const weekday = new Intl.DateTimeFormat(undefined, { weekday: "long" });
const date = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short", year: "numeric" });

export const time = (at: number) => clock.format(at);

const midnight = (at: number) => new Date(at).setHours(0, 0, 0, 0);

export function day(at: number, now = Date.now()): string {
  const days = Math.round((midnight(now) - midnight(at)) / 86_400_000);
  if (days <= 0) return "Today";
  if (days === 1) return "Yesterday";
  return days < 7 ? weekday.format(at) : date.format(at);
}

/** For lists: a time today, otherwise a day. */
export const when = (at: number, now = Date.now()) => (day(at, now) === "Today" ? time(at) : day(at, now));

export function ago(at: number, now = Date.now()): string {
  const minutes = Math.floor(Math.max(0, now - at) / 60_000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

export function size(bytes: number): string {
  if (bytes < 1000) return `${bytes} B`;
  if (bytes < 1_000_000) return `${Math.round(bytes / 1000)} kB`;
  return `${(bytes / 1_000_000).toFixed(1)} MB`;
}

export const STYLES: Record<Style["type"], { name: string; about: string }> = {
  on_call: { name: "On call", about: "Agents answer only when you mention them." },
  coordinator: { name: "Coordinator", about: "One agent gets every message and hands work to the others." },
  maker_reviewer: { name: "Maker and reviewer", about: "One agent does the work, then another checks it." },
  relay: { name: "Relay", about: "Each agent takes a turn, in the order you set." },
  round_table: { name: "Round table", about: "Every agent answers every message." },
  custom: { name: "Custom", about: "Mentioned agents answer and follow instructions you write." },
};

/** Who gets a message that mentions nobody. */
export function whoAnswers(chat: Chat): string {
  const agents = chat.members.filter((member) => member.type === "agent");
  const name = (id: string) => agents.find((agent) => agent.id === id)?.name ?? "An agent";
  if (agents.length === 0) return "No agents here yet.";
  if (chat.kind === "direct") return `${agents.map((agent) => agent.name).join(" and ")} will get what you send.`;
  switch (chat.style.type) {
    case "coordinator":
      return `${name(chat.style.lead)} gets your messages and hands out the work.`;
    case "maker_reviewer":
      return `${name(chat.style.maker)} does the work, then ${name(chat.style.reviewer)} checks it.`;
    case "relay":
      return `Work goes ${chat.style.order.map(name).join(", then ")}.`;
    case "round_table":
      return "Every agent gets your messages.";
    default:
      return "Mention an agent with @ to give it work.";
  }
}

/** "claude_code" is "Claude Code". A name that already has capitals is left alone. */
export function kindName(kind: string): string {
  if (kind === "other") return "Agent";
  if (kind !== kind.toLowerCase()) return kind;
  return kind.split(/[_\s]+/).map((word) => word.charAt(0).toUpperCase() + word.slice(1)).join(" ");
}

const LABELS = 8;

/** Each member keeps one label colour everywhere. The server picks agent ids so their colours differ (AGT-8). */
export function label(id: string): number {
  let hash = 0;
  for (const letter of id) hash = (hash * 31 + letter.charCodeAt(0)) >>> 0;
  return hash % LABELS;
}

export function mentionAt(text: string, caret: number): { start: number; words: string } | null {
  const found = /(^|[^\p{L}\p{N}])@([^@\n]{0,40})$/u.exec(text.slice(0, caret));
  return found ? { start: caret - (found[2]?.length ?? 0) - 1, words: found[2] ?? "" } : null;
}

export function mentionable(members: Member[], me: string, words: string): Member[] {
  const wanted = words.toLocaleLowerCase();
  return members.filter((member) => member.id !== me && member.name.toLocaleLowerCase().startsWith(wanted));
}
